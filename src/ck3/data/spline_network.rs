use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::TigerHashMap;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err, untidy};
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

// undocumented: gfx/map/spline_network/spline_types has no .info file; this follows vanilla.
impl DbKind for SplineType {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.field_integer("id");
        vd.field_integer("default_style");
        vd.field_validated_block("color", validate_color);
        // Vanilla's comment: "Specifed with id numbers"
        vd.field_validated_list("merge_with_types", |token, data| {
            if let Some(id) = token.expect_integer()
                && !data
                    .database
                    .iter_key_block(Item::SplineType)
                    .any(|(_, block)| block.get_field_integer("id") == Some(id))
            {
                let msg = format!("no spline type has id {id}");
                err(ErrorKey::MissingItem).msg(msg).loc(token).push();
            }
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

    pub fn validate_all(db: &Db, _data: &Everything) {
        let mut items: Vec<_> = db.iter_key_block(Item::SplineStyle).collect();
        items.sort_by_key(|(key, _)| key.loc);

        // The game binary: "Terrain type '{}' is mapped by more than one spline style; ignoring
        // it in style '{}'"
        let mut mapped: TigerHashMap<&str, (&Token, &Token)> = TigerHashMap::default();
        for (key, block) in &items {
            if let Some(terrains) = block.get_field_block("terrain_types") {
                for terrain in terrains.iter_values() {
                    if let Some(&(other, other_key)) = mapped.get(terrain.as_str()) {
                        if other_key.loc == key.loc {
                            let msg = format!("terrain {terrain} is listed twice");
                            untidy(ErrorKey::DuplicateItem)
                                .msg(msg)
                                .loc(terrain)
                                .loc_msg(other, "first one")
                                .push();
                        } else {
                            let msg = format!("terrain {terrain} is also mapped by {other_key}");
                            let info = "the game ignores it in the later style";
                            err(ErrorKey::Conflict)
                                .msg(msg)
                                .info(info)
                                .loc(terrain)
                                .loc_msg(other, "other one")
                                .push();
                        }
                    } else {
                        mapped.insert(terrain.as_str(), (terrain, key));
                    }
                }
            }
        }
    }
}

// undocumented: gfx/map/spline_network/spline_styles has no .info file; this follows vanilla.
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
        // The game binary: "Warning, illegal token found in spline style data, defaulting connections
        // to EConnectionSetting::None". TODO: verify whether other values exist; vanilla uses only
        // these two.
        vd.field_choice("connections", &["none", "hidden"]);
        vd.field_precise_numeric("max_connection_angle");
    }
}
