use std::path::PathBuf;

use crate::block::{BV, Block};
use crate::ck3::data::districts::DistrictType;
use crate::ck3::data::provinces::ProvId;
use crate::ck3::data::titles::Titles;
use crate::date::Date;
use crate::everything::Everything;
use crate::fileset::{FileEntry, FileHandler};
use crate::helpers::{TigerHashMap, dup_error};
use crate::item::Item;
use crate::parse::ParserMemory;
use crate::pdxfile::PdxFile;
use crate::report::{ErrorKey, Severity, err, warn};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::{Validator, ValueValidator};
use crate::variables::Variables;

#[derive(Clone, Debug, Default)]
pub struct ProvinceHistories {
    provinces: TigerHashMap<ProvId, ProvinceHistory>,
}

impl ProvinceHistories {
    fn load_item(&mut self, id: ProvId, key: Token, mut block: Block) {
        if let Some(province) = self.provinces.get_mut(&id) {
            // Multiple entries are valid but could easily be a mistake.
            if province.key.loc.kind >= key.loc.kind {
                dup_error(&key, &province.key, "province");
            }
            province.block.append(&mut block);
        } else {
            self.provinces.insert(id, ProvinceHistory::new(key, block));
        }
    }

    pub fn scan_variables(&self, registry: &mut Variables) {
        for item in self.provinces.values() {
            registry.scan(&item.block);
        }
    }

    pub fn validate(&self, data: &Everything) {
        for (provid, item) in &self.provinces {
            item.validate(*provid, data);
        }
    }

    pub fn check_pod_faiths(&self, data: &Everything, titles: &Titles) {
        for bookmark in [
            Date::new(1230, 1, 4),
            Date::new(1230, 1, 5),
            Date::new(1230, 1, 6),
            Date::new(1375, 7, 5),
            Date::new(1510, 1, 3),
        ] {
            for (provid, provhist) in &self.provinces {
                if let Some(capital) = titles.capital_of(*provid) {
                    let religion = provhist.block.get_field_at_date("religion", bookmark);
                    if let Some(religion) = religion.and_then(BV::get_value) {
                        if !data.item_has_property(Item::Faith, religion.as_str(), "is_modded") {
                            let msg = format!(
                                "Vanilla or unknown religion in prov {} (county {}) at {}",
                                provhist.key, capital, bookmark
                            );
                            warn(ErrorKey::PrincesOfDarkness).msg(msg).loc(religion).push();
                        }
                    } else {
                        warn(ErrorKey::PrincesOfDarkness)
                            .msg("no religion")
                            .loc(&provhist.key)
                            .push();
                    }
                }
            }
        }
    }
}

impl FileHandler<Block> for ProvinceHistories {
    fn subpath(&self) -> PathBuf {
        PathBuf::from("history/provinces")
    }

    fn load_file(&self, entry: &FileEntry, parser: &ParserMemory) -> Option<Block> {
        if !entry.filename().to_string_lossy().ends_with(".txt") {
            return None;
        }

        PdxFile::read_detect_encoding(entry, parser)
    }

    fn handle_file(&mut self, _entry: &FileEntry, mut block: Block) {
        for (key, block) in block.drain_definitions_warn() {
            if let Ok(id) = key.as_str().parse() {
                self.load_item(id, key, block);
            } else {
                let msg = "unexpected key, expected only province ids";
                warn(ErrorKey::Validation).msg(msg).loc(key).push();
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProvinceHistory {
    key: Token,
    block: Block,
}

impl ProvinceHistory {
    fn new(key: Token, block: Block) -> Self {
        Self { key, block }
    }

    /// `holding` is the province's explicit holding type at the time of the block, if any
    fn validate_common(
        vd: &mut Validator,
        data: &Everything,
        provid: ProvId,
        holding: Option<&Token>,
    ) {
        vd.field_item("culture", Item::Culture);
        vd.field_item("faith", Item::Faith);
        // undocumented, but it sets the faith (tested in 1.21)
        vd.field_item("religion", Item::Faith);
        // takes priority over faith
        vd.field_item("rite", Item::RiteType);
        if let Some(token) = explicit_holding(vd.field_value("holding")) {
            data.verify_exists(Item::HoldingType, token);
        }
        // The new part of the 1.21 docs replaces buildings with districts. The old fields are
        // still in the structure at the top of the docs, but vanilla no longer uses them.
        vd.replaced_field("buildings", "districts");
        vd.replaced_field("special_building_slot", "special_district_slot");
        vd.replaced_field("special_building", "districts");
        vd.replaced_field("duchy_capital_building", "districts");

        vd.field_validated_block("districts", |block, data| {
            // The docs: "requires an explicit holding to be present - auto doesn't work"
            if holding.is_none() {
                let msg = "districts need an explicit holding";
                let info = "set `holding` in this or an earlier entry; the docs say `auto` doesn't work";
                err(ErrorKey::Validation).msg(msg).info(info).loc(block).push();
            }
            let mut vd = Validator::new(block, data);
            vd.multi_field_validated_block("district", |block, data| {
                let mut vd = Validator::new(block, data);
                // The docs: "Can be used for regular, holding, duchy capital, resource, special and
                // entrepot districts"
                let kinds =
                    &["regular", "holding", "duchy_capital", "resource", "special", "entrepot"];
                validate_district(&mut vd, block, kinds);
                // The game binary: "Trying to add a duchy capital district (in history) to a
                // holding in province {}, which is not a duchy capital", and the same for a resource
                // district in a province "which is not a county capital"
                if let Some(district) = block.get_field_value("type")
                    && let Some((_, district_block)) =
                        data.database.get_key_block(Item::DistrictType, district.as_str())
                {
                    let kind = DistrictType::kind(district_block);
                    let wrong = match kind {
                        "duchy_capital" => !data.titles.is_duchy_capital(provid),
                        "resource" => data.titles.capital_of(provid).is_none(),
                        _ => false,
                    };
                    if wrong {
                        let capital = if kind == "resource" { "county" } else { "duchy" };
                        let msg = format!(
                            "{district} is a {kind} district, but province {provid} is not a {capital} capital"
                        );
                        err(ErrorKey::Validation).msg(msg).loc(district).push();
                    }
                    // The docs: "The holding district must be the one belonging to the holding set
                    // for the province ... a mismatched entry is skipped and logs an error"
                    if kind == "holding"
                        && let Some(holding) = holding
                        && let Some((_, holding_block)) =
                            data.database.get_key_block(Item::HoldingType, holding.as_str())
                        && let Some(primary) = holding_block.get_field_value("primary_district")
                        && !primary.is(district.as_str())
                    {
                        let msg = format!("{district} is not the holding district of {holding}");
                        let info = format!("the game skips it; {holding} has {primary}");
                        err(ErrorKey::Validation).msg(msg).info(info).loc(district).push();
                    }
                }
            });
        });
        // The docs: "Level will default to 1 if not defined and buildings are optional. Other
        // fields are required"
        vd.field_validated_block("trade_post", |block, data| {
            let mut vd = Validator::new(block, data);
            validate_district(&mut vd, block, &["trade_post"]);
            vd.req_field("owner");
            vd.field_item("owner", Item::Character);
        });
        vd.field_validated_value("special_district_slot", |_, vd| {
            validate_district_kind(vd, &["special"]);
        });
        vd.field_validated_value("entrepot_district_slot", |_, vd| {
            validate_district_kind(vd, &["entrepot"]);
        });
        // The defines: "MAX_PROVINCE_SIZE_LEVEL = 10 # Highest named size level (matches
        // province_size_level_0..province_size_level_10)"
        let max_size = data
            .get_defined_string("NProvince|MAX_PROVINCE_SIZE_LEVEL")
            .and_then(Token::get_integer)
            .unwrap_or(10);
        // The game rejects 0 too: "Trying to set province size to invalid number 0" (tested in 1.21)
        vd.field_integer_range("province_size", 1..=max_size);

        vd.field_effect_rooted("effect", Tooltipped::No, Scopes::Province);
    }

    fn validate(&self, provid: ProvId, data: &Everything) {
        data.provinces_ck3.verify_exists_provid(provid, &self.key, Severity::Error);
        // TODO: verify that all county-capital provinces have a culture and religion
        // This needs province mappings to be loaded too
        let mut vd = Validator::new(&self.block, data);
        let holding = explicit_holding(self.block.get_field_value("holding"));
        Self::validate_common(&mut vd, data, provid, holding);
        vd.advice_field("terrain", "removed in 1.20");
        vd.validate_history_blocks(|date, _, block, data| {
            let holding = explicit_holding(
                self.block.get_field_at_date("holding", date).and_then(BV::get_value),
            );
            let mut vd = Validator::new(block, data);
            Self::validate_common(&mut vd, data, provid, holding);
        });
    }
}

/// A district in province history, of one of `kinds`
fn validate_district(vd: &mut Validator, block: &Block, kinds: &[&str]) {
    vd.req_field("type");
    vd.field_validated_value("type", |_, vd| validate_district_kind(vd, kinds));
    // The docs: "Level is for the primary building line of the district, default is 1"
    vd.field_integer_range("level", 1..);
    // Tested in game (1.21.1): history ignores the buildings' `district_level_requirement` and the
    // district's building slots, so neither is checked
    vd.field_validated_list("buildings", |token, data| {
        data.verify_exists(Item::Building, token);
        // Tested in game (1.21.1): history builds a building of another district without an error,
        // into a district whose building lines don't offer it. A district's properties are the
        // buildings of its lines.
        if let Some(district) = block.get_field_value("type")
            && data.item_exists(Item::DistrictType, district.as_str())
            && data.item_exists(Item::Building, token.as_str())
            && !data.database.has_property(
                Item::DistrictType,
                district.as_str(),
                token.as_str(),
                data,
            )
        {
            let msg = format!("{token} is not a building of {district}");
            err(ErrorKey::Validation).msg(msg).loc(token).loc_msg(district, "district").push();
        }
    });
}

fn validate_district_kind(mut vd: ValueValidator, kinds: &[&str]) {
    vd.item(Item::DistrictType);
    if let Some((_, block)) =
        vd.data().database.get_key_block(Item::DistrictType, vd.value().as_str())
    {
        let kind = DistrictType::kind(block);
        if !kinds.contains(&kind) {
            let msg =
                format!("{} is a district of type {kind}, which can't be used here", vd.value());
            let info = format!("expected a district of type {}", kinds.join(", "));
            err(ErrorKey::Validation).msg(msg).info(info).loc(vd.value()).push();
        }
    }
}

/// The holding type that a `holding` value sets: `auto` and `none` set none
fn explicit_holding(holding: Option<&Token>) -> Option<&Token> {
    holding.filter(|holding| !holding.is("auto") && !holding.is("none"))
}
