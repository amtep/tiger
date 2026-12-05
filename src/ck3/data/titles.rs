use std::fmt::{Display, Formatter};
use std::path::PathBuf;
use std::sync::Arc;

use crate::block::Block;
use crate::ck3::data::provinces::ProvId;
use crate::ck3::data::title_types::{
    TitleType, validate_personal_relation, validate_title_properties,
};
use crate::context::ScopeContext;
use crate::everything::Everything;
use crate::fileset::{FileEntry, FileHandler};
use crate::helpers::{TigerHashMap, TigerHashSet, dup_error};
use crate::item::Item;
use crate::parse::ParserMemory;
use crate::pdxfile::PdxFile;
use crate::report::{ErrorKey, err, warn};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;
use crate::variables::Variables;

#[derive(Clone, Debug, Default)]
pub struct Titles {
    titles: TigerHashMap<&'static str, Arc<Title>>,
    baronies: TigerHashMap<ProvId, Arc<Title>>,
}

#[derive(Copy, Clone, Debug, Ord, PartialOrd, Eq, PartialEq)]
pub enum Tier {
    Barony,
    County,
    Duchy,
    Kingdom,
    Empire,
    Hegemony,
}

impl TryFrom<&Token> for Tier {
    type Error = std::fmt::Error;
    fn try_from(value: &Token) -> Result<Self, Self::Error> {
        let s = value.as_str();
        if s.starts_with("b_") {
            Ok(Tier::Barony)
        } else if s.starts_with("c_") {
            Ok(Tier::County)
        } else if s.starts_with("d_") {
            Ok(Tier::Duchy)
        } else if s.starts_with("k_") {
            Ok(Tier::Kingdom)
        } else if s.starts_with("e_") {
            Ok(Tier::Empire)
        } else if s.starts_with("h_") {
            Ok(Tier::Hegemony)
        } else {
            Err(std::fmt::Error)
        }
    }
}

impl TryFrom<Token> for Tier {
    type Error = std::fmt::Error;
    fn try_from(value: Token) -> Result<Self, Self::Error> {
        Tier::try_from(&value)
    }
}

impl Display for Tier {
    fn fmt(&self, f: &mut Formatter) -> Result<(), std::fmt::Error> {
        match *self {
            Tier::Barony => write!(f, "barony"),
            Tier::County => write!(f, "county"),
            Tier::Duchy => write!(f, "duchy"),
            Tier::Kingdom => write!(f, "kingdom"),
            Tier::Empire => write!(f, "empire"),
            Tier::Hegemony => write!(f, "hegemony"),
        }
    }
}

impl Titles {
    pub fn load_item(
        &mut self,
        key: &Token,
        block: &Block,
        parent: Option<&'static str>,
        is_county_capital: bool,
    ) {
        if let Some(other) = self.titles.get(key.as_str())
            && other.key.loc.kind >= key.loc.kind
        {
            dup_error(key, &other.key, "title");
        }
        let title = Arc::new(Title::new(key.clone(), block.clone(), parent, is_county_capital));
        self.titles.insert(key.as_str(), Arc::clone(&title));

        let parent_tier = Tier::try_from(key).unwrap(); // guaranteed by caller
        if parent_tier == Tier::Barony {
            if let Some(provid) = block.get_field_integer("province") {
                if let Ok(provid) = ProvId::try_from(provid) {
                    self.baronies.insert(provid, title);
                } else {
                    err(ErrorKey::Validation)
                        .msg("province id out of range")
                        .loc(block.get_field_value("province").unwrap())
                        .push();
                }
            } else {
                err(ErrorKey::Validation).msg("barony without province id").loc(key).push();
            }
        }

        let mut is_county_capital = parent_tier == Tier::County;
        for (k, block) in block.iter_definitions() {
            if let Ok(tier) = Tier::try_from(k) {
                if tier >= parent_tier {
                    let msg = format!("can't put a {tier} inside a {parent_tier}");
                    err(ErrorKey::TitleTier).msg(msg).loc(k).push();
                }
                self.load_item(k, block, Some(key.as_str()), is_county_capital);
                is_county_capital = false;
            }
        }
    }

    pub fn scan_variables(&self, registry: &mut Variables) {
        for item in self.titles.values() {
            // Title blocks are nested, so the parent check is to avoid re-scanning subordinate titles.
            if item.parent.is_none() {
                registry.scan(&item.block);
            }
        }
    }

    pub fn exists(&self, key: &str) -> bool {
        self.titles.contains_key(key)
    }

    pub fn iter_keys(&self) -> impl Iterator<Item = &Token> {
        self.titles.values().map(|item| &item.key)
    }

    pub fn get(&self, key: &str) -> Option<Arc<Title>> {
        self.titles.get(key).cloned()
    }

    pub fn validate(&self, data: &Everything) {
        for item in self.titles.values() {
            item.validate(data);
        }
    }

    pub fn capital_of(&self, prov: ProvId) -> Option<&str> {
        self.baronies.get(&prov).and_then(|b| b.capital_of())
    }

    /// Return true iff the province is its de jure duchy's capital: the capital of the duchy's
    /// capital county.
    pub fn is_duchy_capital(&self, prov: ProvId) -> bool {
        self.capital_of(prov)
            .and_then(|county| Some((county, self.titles.get(county)?.parent?)))
            .and_then(|(county, duchy)| Some((county, self.titles.get(duchy)?)))
            .is_some_and(|(county, duchy)| {
                duchy.tier == Tier::Duchy && duchy.capital_county() == Some(county)
            })
    }

    /// The provinces of the market capitals: each duchy's `market_capital` if it's a barony in
    /// the duchy, else the capital of the duchy's capital county.
    pub fn market_capitals(&self) -> TigerHashSet<ProvId> {
        let mut provs = TigerHashSet::default();
        for duchy in self.titles.values().filter(|title| title.tier == Tier::Duchy) {
            let market = duchy
                .block
                .get_field_value("market_capital")
                .filter(|barony| {
                    Tier::try_from(*barony) == Ok(Tier::Barony)
                        && self.is_de_jure(duchy.key.as_str(), barony.as_str())
                })
                .and_then(|barony| self.titles.get(barony.as_str()))
                .or_else(|| {
                    let county = self.titles.get(duchy.capital_county()?)?;
                    let (barony, _) = county.first_vassal(Tier::Barony)?;
                    self.titles.get(barony.as_str())
                });
            if let Some(provid) = market.and_then(|barony| barony.province()) {
                provs.insert(provid);
            }
        }
        provs
    }

    /// Return true iff the vassal title is in the de jure land of the liege title.
    /// A title is always in its own de jure.
    pub fn is_de_jure(&self, liege: &str, vassal: &str) -> bool {
        let mut key = vassal;
        while let Some(title) = self.titles.get(key) {
            if key == liege {
                return true;
            }
            key = if let Some(parent) = title.parent {
                parent
            } else {
                return false;
            }
        }
        false
    }
}

impl FileHandler<Block> for Titles {
    fn subpath(&self) -> PathBuf {
        PathBuf::from("common/landed_titles")
    }

    fn load_file(&self, entry: &FileEntry, parser: &ParserMemory) -> Option<Block> {
        if !entry.filename().to_string_lossy().ends_with(".txt") {
            return None;
        }

        PdxFile::read(entry, parser)
    }

    fn handle_file(&mut self, _entry: &FileEntry, mut block: Block) {
        for (key, block) in block.drain_definitions_warn() {
            if Tier::try_from(&key).is_ok() {
                self.load_item(&key, &block, None, false);
            } else {
                warn(ErrorKey::Validation).msg("expected title").loc(key).push();
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Title {
    key: Token,
    block: Block,
    pub tier: Tier,
    pub parent: Option<&'static str>,
    is_county_capital: bool, // for baronies
}

impl Title {
    pub fn new(
        key: Token,
        block: Block,
        parent: Option<&'static str>,
        is_county_capital: bool,
    ) -> Self {
        let tier = Tier::try_from(&key).unwrap(); // guaranteed by caller
        Self { key, block, tier, parent, is_county_capital }
    }

    pub fn validate(&self, data: &Everything) {
        // NOTE: There used to be a check that non-barony titles existed in the
        // title history, but that seems to be optional.
        data.verify_exists(Item::Localization, &self.key);
        let loca = format!("{}_adj", &self.key);
        // Without `_adj`, the game shows the name without tier or article. That reads well for
        // house titles, e.g. "Gaon Company", but not for the others (tested in 1.21).
        let house_title = TitleType::of_title(&self.key, &self.block, data)
            .and_then(|(_, block)| block.get_field_bool("house_title"))
            .unwrap_or(false);
        if self.tier > Tier::Barony && !house_title {
            data.verify_exists_implied(Item::Localization, &loca, &self.key);
        } else {
            data.mark_used(Item::Localization, &loca);
        }
        // The _pre is rarely defined even in vanilla
        let loca = format!("{}_pre", &self.key);
        data.mark_used(Item::Localization, &loca);
        let definite_form = self.property("definite_form", data);
        if definite_form {
            data.localization.suggest(&format!("{}_article", &self.key), &self.key);
        }

        let mut vd = Validator::new(&self.block, data);
        let mut sc = ScopeContext::new(Scopes::Character, &self.key);

        vd.field_item("type", Item::TitleType);
        // The game binary: "Title template '{}' is given the title type '{}' but its key prefix
        // '{}' implied title type '{}'."
        if let Some(itype) = self.block.get_field_value("type")
            && let Some((implied, _)) = TitleType::implied_by(&self.key, data)
            && implied.as_str() != itype.as_str()
        {
            let msg = format!("title type {itype} differs from {implied}, which the key implies");
            warn(ErrorKey::Conflict).msg(msg).loc(itype).loc_msg(implied, "implied type").push();
        }
        // The docs: "Any properties defined after this 'type = bla' definition will override the
        // title type's properties". The title type's properties override those before it, too
        // (tested in 1.21).
        if self.block.has_key("type")
            && let Some((itype, type_block)) = TitleType::of_title(&self.key, &self.block, data)
            && let Some(properties) = type_block.get_field_block("properties")
        {
            for field in self.block.iter_fields().take_while(|field| !field.key().is("type")) {
                if let Some(other) = properties.get_key(field.key().as_str()) {
                    let msg = format!("`{}` before `type` is overridden by {itype}", field.key());
                    let info = "properties after `type` override the title type's";
                    warn(ErrorKey::Conflict)
                        .msg(msg)
                        .info(info)
                        .loc(field.key())
                        .loc_msg(other, "title type's property")
                        .push();
                }
            }
        }
        validate_title_properties(&mut vd);
        vd.advice_field("color2", "no longer used");
        vd.field_bool("de_jure_drift_disabled");
        vd.field_bool("ignore_titularity_for_title_weighting");
        vd.field_item("dlc_feature", Item::DlcFeature);

        validate_personal_relation(&mut vd);

        if self.tier == Tier::Duchy {
            if let Some(token) = vd.field_value("market_capital") {
                data.verify_exists(Item::Title, token);
                if Tier::try_from(token) != Ok(Tier::Barony) {
                    let msg = "market capital must be a barony";
                    err(ErrorKey::TitleTier).msg(msg).loc(token).push();
                } else if !data.titles.is_de_jure(self.key.as_str(), token.as_str()) {
                    // The docs: "in a County that is a de jure vassal of the Duchy", and the game
                    // binary: "Market capital '{}' of '{}' isn't a barony with a holding in one of
                    // its de jure counties; using the capital county's capital."
                    let msg = format!("market capital `{token}` is not in de jure `{}`", self.key);
                    let info = "the game uses the capital of the capital county instead";
                    warn(ErrorKey::TitleTier).msg(msg).info(info).loc(token).push();
                }
            }
        } else {
            vd.ban_field("market_capital", || "duchies");
        }

        vd.advice_field(
            "male_names",
            "replaced with `holding_regnal_male_names` and `posthumous_regnal_male_names`",
        );
        vd.advice_field(
            "female_names",
            "replaced with `holding_regnal_female_names` and `posthumous_regnal_female_names`",
        );
        vd.field_list_items("holding_regnal_male_names", Item::Localization);
        vd.field_list_items("posthumous_regnal_male_names", Item::Localization);
        vd.field_list_items("holding_regnal_female_names", Item::Localization);
        vd.field_list_items("posthumous_regnal_female_names", Item::Localization);

        vd.field_choice("disable_regnal_numbers", &["never", "auto", "always"]);
        vd.advice_field("enable_regnal_numbers", "replaced with `disable_regnal_numbers` in 1.18");

        if Tier::try_from(&self.key) == Ok(Tier::Barony) {
            // TODO: check that no two baronies have the same province
            vd.field_item("province", Item::Province);
        }

        vd.field_script_value_no_breakdown("ai_primary_priority", &mut sc);

        vd.field_trigger("can_create", Tooltipped::Yes, &mut sc);
        vd.field_trigger("can_create_on_partition", Tooltipped::No, &mut sc);
        vd.field_trigger("can_destroy", Tooltipped::Yes, &mut sc);

        vd.field_validated_block("cultural_names", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_value_fields(|key, token| {
                data.verify_exists(Item::NameList, key);
                data.verify_exists(Item::Localization, token);
                let loca = format!("{token}_adj");
                data.mark_used(Item::Localization, &loca);
                if definite_form {
                    let loca = format!("{token}_article");
                    data.mark_used(Item::Localization, &loca);
                }
            });
        });

        let mut has_de_jure_land = false;
        // The blocks are validated by the next level Title
        vd.unknown_block_fields(|key, _| {
            if Tier::try_from(key).is_err() {
                let msg = format!("unknown field `{key}`");
                warn(ErrorKey::UnknownField).msg(msg).loc(key).push();
            } else {
                has_de_jure_land = true;
            }
        });
        let landless = self.property("landless", data);
        if self.tier == Tier::County && !has_de_jure_land && !landless {
            err(ErrorKey::Validation).msg("county with no baronies!").loc(&self.key).push();
        }
        // The game binary: "Landless title {} has no capital defined. Needed to ensure proper
        // on-map location"
        if self.tier > Tier::Barony && landless && !self.block.has_key("capital") {
            let msg = "landless titles need a `capital`";
            err(ErrorKey::FieldMissing).msg(msg).loc(&self.key).push();
        }
        // Check capital after the above loop, to have the has_de_jure_land result.
        if let Some(token) = vd.field_value("capital") {
            data.verify_exists(Item::Title, token);
            if Tier::try_from(token) != Ok(Tier::County) {
                let msg = "capital must be a county";
                err(ErrorKey::TitleTier).msg(msg).loc(token).push();
            } else if self.tier == Tier::Duchy
                && has_de_jure_land
                && !data.titles.is_de_jure(self.key.as_str(), token.as_str())
            {
                let msg = format!("capital `{token}` is not in de jure `{}`", self.key);
                warn(ErrorKey::TitleTier).msg(msg).loc(token).push();
            }
        }
    }

    /// A title property, from the title's own setting or else its title type's `properties`. The
    /// type's properties override the title's own settings before an explicit `type`.
    fn property(&self, name: &str, data: &Everything) -> bool {
        let mut after_type = !self.block.has_key("type");
        let mut own = None;
        let mut own_before_type = None;
        for field in self.block.iter_fields() {
            if field.key().is("type") {
                after_type = true;
            } else if field.key().is(name)
                && let Some(token) = field.bv().get_value()
            {
                if after_type {
                    own = Some(token.is("yes"));
                } else {
                    own_before_type = Some(token.is("yes"));
                }
            }
        }
        own.or_else(|| {
            let (_, block) = TitleType::of_title(&self.key, &self.block, data)?;
            block.get_field_block("properties")?.get_field_bool(name)
        })
        .or(own_before_type)
        .unwrap_or(false)
    }

    /// The capital county of a duchy: its `capital`, else its first county. The docs give no
    /// default, but with this one every vanilla road ends at a market capital.
    fn capital_county(&self) -> Option<&str> {
        self.block
            .get_field_value("capital")
            .or_else(|| self.first_vassal(Tier::County).map(|(key, _)| key))
            .map(Token::as_str)
    }

    /// The first direct vassal title of the given tier
    fn first_vassal(&self, tier: Tier) -> Option<(&Token, &Block)> {
        self.block.iter_definitions().find(|(key, _)| Tier::try_from(*key) == Ok(tier))
    }

    /// The province of a barony
    fn province(&self) -> Option<ProvId> {
        ProvId::try_from(self.block.get_field_integer("province")?).ok()
    }

    fn capital_of(&self) -> Option<&str> {
        if self.is_county_capital { self.parent } else { None }
    }
}
