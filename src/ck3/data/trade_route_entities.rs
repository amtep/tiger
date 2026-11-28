use std::ops::Bound;

use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::TigerHashSet;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct TradeRouteEntity {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TradeRouteEntity, TradeRouteEntity::add)
}

impl TradeRouteEntity {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TradeRouteEntity, key, block, Box::new(Self {}));
    }
}

impl DbKind for TradeRouteEntity {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // TODO: 1.21 check the spline types once gfx/map/spline_network/spline_types is loaded,
        // and that they are all land or all naval types, as the docs require
        vd.field_validated_list("valid_spline_types", |_, _| ());
        vd.field_numeric("speed");
        vd.field_numeric("min_caravan_distance");
        vd.field_integer("max_count");
        vd.field_integer("max_path_length");
        // The docs say the triggers and `count` are evaluated against the trade route owner
        vd.field_trigger_rooted("possible", Tooltipped::No, Scopes::Character);

        let mut tags: TigerHashSet<String> = TigerHashSet::default();
        vd.field_validated_block("tags", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_block_fields(|tag, block| {
                tags.insert(tag.to_string());
                let mut vd = Validator::new(block, data);
                vd.field_trigger_rooted("trigger", Tooltipped::No, Scopes::Character);
            });
        });

        // The docs: "Either every entry of the type sets it or none"
        let mut with_offset = Vec::new();
        let mut without_offset = Vec::new();
        vd.field_validated_block("route_entities", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_block_fields(|name, block| {
                if block.has_key("path_offset") {
                    with_offset.push(name.clone());
                } else {
                    without_offset.push(name.clone());
                }
                let mut vd = Validator::new(block, data);
                vd.field_validated_list("tags", |token, _| {
                    if !tags.contains(token.as_str()) {
                        let msg = format!("tag {token} is not defined in `tags` of {key}");
                        err(ErrorKey::MissingItem).msg(msg).loc(token).push();
                    }
                });
                vd.req_field("entity");
                vd.field_item("entity", Item::Entity);
                vd.req_field("position");
                vd.field_integer_range("position", 0..);
                vd.req_field("entity_length");
                vd.field_numeric_range("entity_length", (Bound::Excluded(0.0), Bound::Unbounded));
                vd.field_numeric("path_offset");
                vd.field_numeric("side_offset");
                vd.field_numeric("scale");
                vd.field_script_value_rooted("count", Scopes::Character);
            });
        });
        if let (Some(first), Some(other)) = (with_offset.first(), without_offset.first()) {
            let msg = format!("{other} has no `path_offset`, but {first} has one");
            let info = "either every entry of the type sets it or none";
            err(ErrorKey::Validation)
                .msg(msg)
                .info(info)
                .loc(other)
                .loc_msg(first, "has one")
                .push();
        }
    }
}
