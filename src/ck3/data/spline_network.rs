use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::token::Token;
use crate::validate::validate_color;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct SplineType {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::SplineType, SplineType::add)
}

impl SplineType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::SplineType, key, block, Box::new(Self {}));
    }
}

// There is no .info file; this follows vanilla.
impl DbKind for SplineType {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.field_integer("id");
        vd.field_integer("default_style");
        vd.field_validated_block("color", validate_color);
        // Vanilla's comment: "Specifed with id numbers"
        vd.field_validated_list("merge_with_types", |token, _| {
            token.expect_integer();
        });
        vd.field_integer("anchor_sparsity");
        vd.field_integer("anchor_type");
    }
}

#[derive(Clone, Debug)]
pub struct SplineStyle {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::SplineStyle, SplineStyle::add)
}

impl SplineStyle {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::SplineStyle, key, block, Box::new(Self {}));
    }
}

// There is no .info file; this follows vanilla.
impl DbKind for SplineStyle {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.field_integer("id");
        vd.field_list_items("terrain_types", Item::Terrain);
        vd.field_validated_block("spline", |block, data| {
            let mut vd = Validator::new(block, data);
            for field in &[
                "uv_scale",
                "width",
                "smooth_fade_distance",
                "tesselation_max_angle",
                "tesselation_min_distance",
                "tesselation_max_distance",
                "opacity_fade_distance",
                "end_fadeout_distance",
            ] {
                vd.field_precise_numeric(field);
            }
            vd.field_bool("uv_rounding");
            vd.field_integer("smooth_iterations");
            vd.field_integer("smooth_kernel_size");
        });
        vd.field_validated_block("effect", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_value("effectname");
            vd.field_item("shaderfile", Item::File);
            vd.multi_field_validated_block("texture_set", |block, data| {
                let mut vd = Validator::new(block, data);
                vd.field_value("name");
                vd.multi_field_validated_block("texture", |block, data| {
                    let mut vd = Validator::new(block, data);
                    vd.field_item("file", Item::File);
                    vd.field_bool("srgb");
                });
            });
        });
        // TODO: vanilla uses only `none` and `hidden`
        vd.field_value("connections");
        vd.field_precise_numeric("max_connection_angle");
    }
}
