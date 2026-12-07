use crate::block::Block;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct AiRegionalObjective {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::AiRegionalObjective, AiRegionalObjective::add)
}

impl AiRegionalObjective {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::AiRegionalObjective, key, block, Box::new(Self {}));
    }
}

impl DbKind for AiRegionalObjective {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // Shown in the AI's regional objective tooltips
        data.mark_used(Item::Localization, key.as_str());

        let sc_builder = |key: &Token| {
            let mut sc = ScopeContext::new(Scopes::Country, key);
            sc.define_name("target_region", Scopes::StrategicRegion, key);
            sc.define_name("target_stance", Scopes::AiStrategicRegionStanceType, key);
            sc
        };

        vd.req_field("stances");
        vd.field_list_items("stances", Item::AiStrategicRegionStanceType);

        vd.field_trigger_builder("possible", Tooltipped::No, sc_builder);
        vd.req_field("complete");
        vd.field_trigger_builder("complete", Tooltipped::No, sc_builder);
        vd.field_trigger_builder("invalid", Tooltipped::No, sc_builder);
        vd.field_trigger_builder("country_target", Tooltipped::No, |key| {
            let mut sc = sc_builder(key);
            sc.define_name("target_country", Scopes::Country, key);
            sc
        });
        vd.field_trigger_builder("state_target", Tooltipped::No, |key| {
            let mut sc = sc_builder(key);
            sc.define_name("target_state", Scopes::State, key);
            sc
        });

        vd.field_effect_builder("on_create", Tooltipped::No, sc_builder);
        vd.field_effect_builder("on_complete", Tooltipped::No, sc_builder);
        vd.field_effect_builder("on_invalid", Tooltipped::No, sc_builder);

        vd.field_script_value_no_breakdown_builder("weight", sc_builder);
    }
}

#[derive(Clone, Debug)]
pub struct AiShipCategory {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::AiShipCategory, AiShipCategory::add)
}

impl AiShipCategory {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::AiShipCategory, key, block, Box::new(Self {}));
    }
}

impl DbKind for AiShipCategory {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        vd.field_trigger_rooted("can_build", Tooltipped::No, Scopes::Country);
    }
}
