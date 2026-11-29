use crate::block::Block;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct SuccessionAppointment {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::SuccessionAppointment, SuccessionAppointment::add)
}

impl SuccessionAppointment {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::SuccessionAppointment, key, block, Box::new(Self {}));
    }
}

impl DbKind for SuccessionAppointment {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        let mut sc = ScopeContext::new(Scopes::Character, key);
        sc.define_name("title", Scopes::LandedTitle, key);

        vd.field_script_value("candidate_score", &mut sc);
        vd.field_list_choice("default_candidates", CANDIDATE_TYPES);
        vd.advice_field("invested_candidates", "removed in 1.18");
        vd.field_choice("level", &["merit", "prestige", "piety", "influence"]);

        vd.field_bool("allow_children");
        vd.replaced_field(
            "allow_same_tier_candidates",
            "`allowed_candidate_tier = lower_or_equal`",
        );
        vd.field_choice("allowed_candidate_tier", &["lower", "lower_or_equal", "any"]);
        vd.field_bool("cooldown");
        vd.field_bool("use_investment_cap");
        vd.field_bool("limit_to_de_jure");
        // The 1.21 docs replace it with `limit_to_de_jure`, and vanilla changed
        // `keep_top_tier_titles_together = yes` to `limit_to_de_jure = no`
        vd.replaced_field(
            "keep_top_tier_titles_together",
            "`limit_to_de_jure`, with the opposite meaning",
        );
        vd.field_choice("allow_out_of_realm_investment", &["none", "all", "landed", "landless"]);
    }
}

const CANDIDATE_TYPES: &[&str] = &[
    "holder_close_family",
    "holder_close_extended_family",
    "holder_house_member",
    "landed_vassal",
    "landed_vassal_close_family",
    "landed_vassal_close_extended_family",
    "landed_vassal_house_member",
    "unlanded_noble_house_head",
    "unlanded_noble_close_family",
    "unlanded_noble_close_extended_family",
    "unlanded_noble_house_member",
    "holder_councilor",
    "holder_court_position",
    "direct_subject",
    "direct_landed_vassal",
    "direct_landed_vassal_same_government",
    // The docs say these only work for theocratic appointment for clerical regions
    "clerical_region_clergy_councilor",
    "clerical_region_clergy",
];
