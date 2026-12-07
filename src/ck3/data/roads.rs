use crate::block::Block;
use crate::ck3::data::provinces::ProvId;
use crate::ck3::modif::ModifKinds;
use crate::ck3::tables::modifs::lookup_modif;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::{TigerHashMap, TigerHashSet};
use crate::item::{Item, ItemLoader};
use crate::modif::validate_modifs;
use crate::report::{ErrorKey, err, untidy, warn};
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct RoadType {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::RoadType, RoadType::add)
}

impl RoadType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::RoadType, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, data: &Everything) {
        // The landed title docs: "Both end points of every road must be a market capital ...
        // Roads not ending at a market capital will error on startup." The game binary: "Road
        // type '{}' province '{}' isn't trade market location."
        let markets = data.titles.market_capitals();
        for (_, block) in db.iter_key_block(Item::RoadType) {
            let Some(provinces) = block.get_field_block("provinces") else {
                continue;
            };
            let mut ends: Vec<&Token> = provinces.iter_values().take(1).collect();
            ends.extend(provinces.iter_values().skip(1).last());
            for end in ends {
                if data.item_exists(Item::Province, end.as_str())
                    && let Some(provid) = end.get_integer().and_then(|i| ProvId::try_from(i).ok())
                    && !markets.contains(&provid)
                {
                    let msg =
                        format!("province {end} at the end of the road is not a market capital");
                    let info = "a market capital is a duchy's `market_capital`, or else the capital of its capital county";
                    err(ErrorKey::Validation).msg(msg).info(info).loc(end).push();
                }
            }
        }
    }
}

impl DbKind for RoadType {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The game binary: "Road tier value must be between 0-5 inclusive near {}"
        vd.field_integer_range("tier", 0..=5);
        // The game binary: "Road type '{}' has an invalid asset id '{}', it should be 0 (dirtroad)
        // or 1 (naval)."
        vd.field_integer_range("spline_asset_id", 0..=1);

        vd.req_field("provinces");
        vd.field_list_items("provinces", Item::Province);
        if let Some(provinces) = block.get_field_block("provinces") {
            // The game binary: "Road type '{}' has less than 2 provinces, at least 2 are required
            // for a valid road."
            if provinces.iter_values().count() < 2 {
                let msg = "a road needs at least 2 provinces";
                err(ErrorKey::Validation).msg(msg).loc(provinces).push();
            }
            // The game binary: "road_type '{}' has multiple entries for the province '{}'"
            let mut seen: TigerHashSet<&Token> = TigerHashSet::default();
            for province in provinces.iter_values() {
                if let Some(&other) = seen.get(province) {
                    let msg = format!("province {province} is listed twice");
                    untidy(ErrorKey::DuplicateItem)
                        .msg(msg)
                        .loc(province)
                        .loc_msg(other, "first one")
                        .push();
                } else {
                    seen.insert(province);
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoadModifiers {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::RoadModifiers, RoadModifiers::add)
}

impl RoadModifiers {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::RoadModifiers, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        let mut items: Vec<_> = db.iter_key_block(Item::RoadModifiers).collect();
        items.sort_by_key(|(key, _)| key.loc);

        // The docs: "'road_modifiers_default' is required by code and must not be removed."
        if !items.iter().any(|(key, _)| key.is("road_modifiers_default"))
            && let Some((key, _)) = items.first()
        {
            let msg = "road_modifiers_default is missing";
            let info = "the docs say the game requires it";
            err(ErrorKey::MissingItem).msg(msg).info(info).loc(*key).push();
        }

        // The game binary: "Road '{}' is claimed by both road modifiers '{}' and '{}'. The latter
        // is ignored."
        let mut claimed: TigerHashMap<&str, (&Token, &Token)> = TigerHashMap::default();
        for (key, block) in &items {
            if let Some(roads) = block.get_field_block("type") {
                for road in roads.iter_values() {
                    if let Some(&(other, other_key)) = claimed.get(road.as_str()) {
                        if other_key == *key {
                            let msg = format!("road {road} is listed twice");
                            untidy(ErrorKey::DuplicateItem)
                                .msg(msg)
                                .loc(road)
                                .loc_msg(other, "first one")
                                .push();
                        } else {
                            let msg = format!("road {road} is also claimed by {other_key}");
                            let info = "the game ignores the later claim";
                            err(ErrorKey::Conflict)
                                .msg(msg)
                                .info(info)
                                .loc(road)
                                .loc_msg(other, "other claim")
                                .push();
                        }
                    } else {
                        claimed.insert(road.as_str(), (road, key));
                    }
                }
            }
        }
    }
}

impl DbKind for RoadModifiers {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // undocumented, but in the game binary ("Road modifiers '{}' names no roads in 'type', so
        // it applies to nothing"), and vanilla's comments say: "Sets for specific roads name them
        // in 'type'", and "An entry with no 'type' applies to all roads that no other entry claims."
        vd.field_list_items("type", Item::RoadType);
        // The docs: "Sea roads (road types with spline_asset_id = 1) grant none of them."
        if let Some(roads) = block.get_field_block("type") {
            for road in roads.iter_values() {
                if let Some((_, road_block)) =
                    data.database.get_key_block(Item::RoadType, road.as_str())
                    && road_block.get_field_integer("spline_asset_id") == Some(1)
                {
                    let msg = format!("{road} is a sea road, which gets no road modifiers");
                    err(ErrorKey::Validation).msg(msg).loc(road).push();
                }
            }
        }
        // The game binary: "Road modifiers '{}' names no roads in 'type', so it applies to nothing.
        // Only '{}' may leave it empty."
        if !key.is("road_modifiers_default")
            && block.get_field_block("type").is_none_or(|b| b.iter_values().next().is_none())
        {
            let msg = "these road modifiers name no roads in `type`, so they apply to nothing";
            let info = "only road_modifiers_default may leave it empty";
            err(ErrorKey::Validation).msg(msg).info(info).loc(key).push();
        }

        // The .info file says that travel_modifier and character_modifier are per tier only, and
        // vanilla's comments say: "The first three blocks at entry level apply at every tier."
        // TODO: verify the blocks at entry level, which only vanilla's comments show
        validate_road_modifier_blocks(&mut vd, false);
        for tier in 0..=5 {
            vd.field_validated_block(&format!("tier_{tier}"), |block, data| {
                let mut vd = Validator::new(block, data);
                validate_road_modifier_blocks(&mut vd, true);
            });
        }
    }
}

fn validate_road_modifier_blocks(vd: &mut Validator, in_tier: bool) {
    // The last two blocks are per tier only. The third field is the only modif that has an effect.
    const FIELDS: &[(&str, ModifKinds, Option<&str>)] = &[
        ("modifier", ModifKinds::Road, None),
        ("province_modifier", ModifKinds::Province, None),
        ("trade_route_modifier", ModifKinds::TradeRoute, None),
        ("travel_modifier", ModifKinds::TravelPlan, None),
        // The docs: "Read as the army moves, so only movement_speed has an effect."
        ("character_modifier", ModifKinds::Character, Some("movement_speed")),
    ];
    let fields = if in_tier { FIELDS } else { &FIELDS[..3] };
    for &(field, kinds, only) in fields {
        vd.field_validated_block(field, |block, data| {
            let vd = Validator::new(block, data);
            validate_modifs(block, data, kinds, vd);
            if let Some(only) = only {
                // Keys that are no modifs of these kinds are reported by validate_modifs.
                for (key, _) in block.iter_assignments() {
                    if !key.is(only)
                        && lookup_modif(key, data, None).is_some_and(|mk| mk.intersects(kinds))
                    {
                        let msg = format!("{key} has no effect here");
                        let info = format!("the docs say only {only} has an effect for roads");
                        warn(ErrorKey::Validation).msg(msg).info(info).loc(key).push();
                    }
                }
            }
        });
    }
}
