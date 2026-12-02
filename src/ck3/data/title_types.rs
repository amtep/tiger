use crate::block::Block;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::desc::validate_desc;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validate::validate_possibly_named_color;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct TitleType {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TitleType, TitleType::add)
}

impl TitleType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TitleType, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // Vanilla says these are "used by code, and must not be removed", and the game binary has
        // their names
        const REQUIRED: &[&str] = &[
            "title_type_default_dynamic",
            "title_type_default_static",
            "title_type_holy_order",
            "title_type_landless_adventurer",
            "title_type_mercenary_company",
            "title_type_noble_family",
            "title_type_nomad",
        ];
        let mut items: Vec<_> = db.iter_key_block(Item::TitleType).collect();
        items.sort_by_key(|(key, _)| key.loc);
        if let Some((first, _)) = items.first() {
            for required in REQUIRED {
                if !items.iter().any(|(key, _)| key.is(required)) {
                    let msg = format!("{required} is missing");
                    let info = "vanilla says the game requires it";
                    err(ErrorKey::MissingItem).msg(msg).info(info).loc(*first).push();
                }
            }
        }
    }

    /// The title type that a landed title's key prefix implies. The docs: in game start titles,
    /// the prefix "should be preceded by only a tier prefix", e.g. `c_nf_hosoda`.
    pub fn implied_by<'a>(title: &Token, data: &'a Everything) -> Option<(&'a Token, &'a Block)> {
        let rest = title.as_str().get(2..)?;
        data.database.iter_key_block(Item::TitleType).find(|(_, block)| {
            block.get_field_value("prefix").is_some_and(|prefix| {
                rest.strip_prefix(prefix.as_str()).is_some_and(|rest| rest.starts_with('_'))
            })
        })
    }

    /// The title type of a landed title: its `type`, else the one its key prefix implies, else
    /// the docs' default `title_type_default_static`
    pub fn of_title<'a>(
        title: &Token,
        block: &Block,
        data: &'a Everything,
    ) -> Option<(&'a Token, &'a Block)> {
        if let Some(itype) = block.get_field_value("type") {
            return data.database.get_key_block(Item::TitleType, itype.as_str());
        }
        Self::implied_by(title, data)
            .or_else(|| data.database.get_key_block(Item::TitleType, "title_type_default_static"))
    }
}

impl DbKind for TitleType {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // Vanilla has this key for 8 of the 11 types
        data.mark_used(Item::Localization, key.as_str());

        vd.field_value("prefix");
        vd.field_bool("trade_post");
        vd.field_item("domicile_type", Item::DomicileType);
        vd.field_bool("landless");
        vd.field_bool("house_title");
        vd.field_validated_block("properties", |block, data| {
            let mut vd = Validator::new(block, data);
            validate_title_properties(&mut vd);
        });

        validate_personal_relation(&mut vd);
    }
}

/// The personal relation entry that both landed titles and title types can set.
pub fn validate_personal_relation(vd: &mut Validator) {
    let sc_entry = |key: &Token| {
        let mut sc = ScopeContext::new(Scopes::Character, key);
        sc.define_name("target", Scopes::Character, key);
        sc.define_name("title", Scopes::LandedTitle, key);
        sc.define_name("liege", Scopes::Character, key);
        sc.define_name("vassal", Scopes::Character, key);
        sc
    };
    vd.field_validated_build_sc("personal_relation_entry", sc_entry, validate_desc);
    vd.field_trigger_rooted("personal_relation_vassal", Tooltipped::No, Scopes::Character);
}

/// The title properties that both landed titles and title types can set.
pub fn validate_title_properties(vd: &mut Validator) {
    vd.field_validated("color", validate_possibly_named_color);
    vd.field_bool("figurehead");
    vd.field_bool("allow_domicile");
    vd.field_bool("definite_form");
    vd.field_bool("ruler_uses_title_name");
    vd.field_bool("can_be_named_after_dynasty");
    vd.field_bool("landless");
    vd.field_bool("require_landless");
    vd.field_bool("no_automatic_claims");
    vd.field_bool("always_follows_primary_heir");
    vd.field_bool("destroy_if_invalid_heir");
    vd.field_bool("destroy_on_succession");
    vd.field_bool("delete_on_destroy");
    vd.field_bool("delete_on_gain_same_tier");
    vd.field_bool("noble_family");
    vd.field_bool("nomad");
    vd.field_bool("can_use_nomadic_naming");
}
