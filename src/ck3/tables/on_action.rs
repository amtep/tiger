// LAST UPDATED CK3 VERSION 1.21.2
// See `on_actions.log` from the game data dumps, and the vanilla comments in common/on_action/
pub const ON_ACTION_SCOPES: &str = "
	on_accolade_rank_change = {
		root = accolade
		positive = bool
	}
	on_accolade_glory_change = {
		root = accolade
		glory = value
	}
	on_accolade_created = {
		root = accolade
	}
	on_accolade_acclaimed_death = {
		root = accolade
		old_acclaimed_knight = character
		new_accolade_type = bool
	}
	on_accolade_acclaimed_removal = on_accolade_acclaimed_death
	on_accolade_new_acclaimed_knight = {
		root = accolade
		glory = value
		new_accolade_type = bool
		new_acclaimed_knight = character
	}
        on_accolade_create_squire = {
		root = accolade
		old_acclaimed_knight = character
		new_accolade_type = bool
                new_owner = character
        }
        on_accolade_succession = {
		root = accolade
                new_owner = character
        }

	on_alliance_added = {
		root = none
		first = character
		second = character
	}
	on_alliance_removed = on_alliance_added
	on_alliance_broken = {
		root = none
		first = character
		second = character
		list = { first = character }
		list = { second = character }
	}

	on_army_monthly = {
		root = character
		army = army
	}
	on_army_enter_province = on_army_monthly
	on_siege_looting = {
		root = character
		county = landed_title
		barony = landed_title
		previous_controller = character
	}
	on_county_occupied = {
		root = character
		county = landed_title
		barony = landed_title
		previous_controller = character
		war = war
	}
	on_siege_completion = {
		root = character
		county = landed_title
		barony = landed_title
		previous_controller = character
		war = war
		list = { occupied_baronies = landed_title }
	}
	on_liberation_siege_completion = {
		root = character
		barony = landed_title
		county = landed_title
		previous_controller = character
		war = war
		list = { liberated_baronies = landed_title }
	}
	on_raid_action_start = {
		root = army
		raider = character
		barony = landed_title
		county = landed_title
	}
	on_raid_action_completion = on_raid_action_start
	on_raid_action_weekly = on_raid_action_start
	on_raid_loot_delivered = {
		root = army
		raider = character
		raid_loot = value
	}
	on_defeat_raid_army = {
		root = army
		raider = character
		receiver = character
	}

	on_building_completed = {
		root = province
		character = character # may be unset
	}

	on_building_started = {
		root = province
		character = character # may be unset
	}

	on_building_cancelled = {
		root = province
		character = character # may be unset
	}

	on_birth_mother = {
		root = character
		child = character
		mother = character
		real_father = character
		father = character
	}
	on_birth_father = on_birth_mother
	on_birth_real_father = on_birth_mother
	on_birth_child = {
		root = character
		child = character
		mother = character
		real_father = character
		father = character
		is_bastard = bool
	}
	on_pregnancy_mother = {
		root = character
		mother = character
		real_father = character
		father = character
	}
	on_pregnancy_father = on_pregnancy_mother
	on_pregnancy_ended_mother = on_pregnancy_mother

	on_combat_end_winner = {
		root = combat_side
		wipe = bool
	}
	on_combat_end_loser = on_combat_end_winner

	on_councillor_left = {
		root = character
		old_employer = character
		council_task = council_task
		councillor = character
	}
	on_leave_council = {
		root = character
		council_task = council_task # undocumented
		councillor = character # undocumented
	}
	on_fired_from_council = {
		root = character
		council_task = council_task
		councillor = character
		new_councillor = character # may be unset
	}

	on_stress_level_reduced = {
		root = character
	}
	on_stress_level_1 = on_stress_level_reduced
	on_stress_level_2 = on_stress_level_reduced
	on_stress_level_3 = on_stress_level_reduced
	on_stress_level_4 = on_stress_level_reduced

	on_county_faith_change = {
		root = landed_title
		old_faith = faith
	}
	on_province_size_level_increased = {
		root = province
		county = landed_title
		barony = landed_title
	}
	on_province_size_level_decreased = on_province_size_level_increased
	on_county_culture_change = {
		root = landed_title
		old_culture = culture
	}

	on_character_culture_change = {
		root = character
	}

	on_dynasty_created = { # undocumented
		root = dynasty
	}

	on_became_dynasty_head = {
		root = character
		dynasty = dynasty
	}

	on_became_house_head = {
		root = character
		house = dynasty_house
	}

	on_trigger_court_events = {
		root = character
	}
	on_absent_from_royal_court = {
		root = character
		value = value
	}
	on_court_grandeur_level_changed = {
		root = character
		old_value = value
		new_value = value
	}
	on_court_language_changed = {
		root = character
		target_character = character
	}
	on_court_type_changed = {
		root = character
	}
	on_player_royal_court_first_gained = {
		root = character
	}

	on_courtier_decided_to_move_to_pool = {
		root = character
		courtier = character
		liege = character
		list = { characters = character }
	}
	on_courtier_ready_to_move_to_pool = {
		root = character
		courtier = character
		liege = character
		list = { characters = character }
		destination = province # may be unset
	}
	on_guest_arrived_from_pool = {
		root = character
		guest = character
		host = character
		list = { characters = character }
	}
	on_guest_ready_to_move_to_pool = {
		root = character
		guest = character
		host = character
		list = { characters = character }
		destination = province # may be unset
	}
	on_join_court = {
		root = character
		new_employer = character
		old_employer = character # may be unset
	}
	on_leave_court = {
		root = character
		old_employer = character
	}

	on_tradition_removed = {
		root = culture
		tradition = culture_tradition
	}
	on_tradition_added = on_tradition_removed
	on_culture_created = {
		root = culture
		founder = character
	}
	on_county_auto_granted_to_liege_culture = {
		root = culture
		actor = character
		landed_title = landed_title
	}
	on_county_auto_granted_to_local_culture = on_county_auto_granted_to_liege_culture

	on_death = {
		root = character
		killer = character # may be unset
		death_reason = flag
		artifact = artifact # may be unset
	}
	on_natural_death_second_chance = {
		root = character
	}

	on_entered_diarchy = {
		root = character
		reason = flag
	}
	on_left_diarchy = {
		root = character
		old_diarch = character
	}
	on_diarch_change = {
		root = character
		reason = flag
		old_diarch = character
	}
	on_diarch_designation = {
		root = character
		former_designated_diarch = character
	}

	on_holy_order_new_lease = {
		root = holy_order
		patron = character
		barony = landed_title
	}
	on_holy_order_hired = {
		root = holy_order
		patron = character
		actor = character
	}
	on_holy_order_destroyed = {
		root = faith
		title = landed_title
		leader = character
	}
	yearly_holy_order_pulse = {
		root = holy_order
		founder = character
		leader = character
		province = province
		title = landed_title
		rite = rite
	}

	on_perks_refunded = {
		root = character
	}

	on_ruler_designer_finished = {
		root = character
		ruler_designer = flag
	}

	on_character_created = {
		root = character
		creation_reason = flag
	}
	on_player_character_change = {
		root = character
		previous_player_character = character
	}

	on_trait_gained = {
		root = character
		trait = trait
	}
	on_trait_lost = on_trait_gained

	on_hook_used = {
		root = character
		target = character
	}

	on_artifact_changed_owner = {
		root = artifact
		owner = character
		old_owner = character
		old_holy_site = holy_site # may be unset
	}
	on_holy_site_artifact_enshrined = {
		root = artifact
		holy_site = holy_site
		actor = character
		replacing = artifact # may be unset
	}
	on_holy_site_artifact_removed = on_holy_site_artifact_enshrined
	on_artifact_changed_holy_site_owner = {
		root = artifact
		holy_site = holy_site # may be unset
		old_holy_site = holy_site # may be unset
		old_owner = character # may be unset
	}
	on_artifact_succession = {
		root = artifact
		owner = character
		old_owner = character
		old_primary = landed_title
	}
	on_artifact_broken_through_decay = {
		root = artifact
		owner = character
	}
	on_artifact_broken_through_effect = on_artifact_broken_through_decay
	on_artifact_durability_very_low = on_artifact_broken_through_decay
	on_artifact_durability_low = {
		root = character
		artifact = artifact # undocumented
	}
	on_artifact_claim_gained = {
		root = character
		owner = character
		artifact = artifact
	}
	on_artifact_claim_lost = on_artifact_claim_gained

	on_commander_combat_finished = {
		root = character
		combat_side = combat_side
		victory = bool
	}
	on_army_combat_finished = {
		root = character
		combat_side = combat_side
		victory = bool
		list = { commanders = character }
		list = { knights = character }
	}

	on_betrothal = {
		root = character
		second = character
	}
	on_marriage = {
		root = character
		spouse = character
	}
	on_divorce = {
		root = character
		spouse = character
		reason = flag
	}
	on_concubinage = {
		root = character
		concubine = character
	}
	on_concubinage_end = {
		root = character
		concubine = character
		reason = flag
	}
	on_betrothal_broken = {
		root = character
		second = character
		reason = flag
	}

	on_game_start = {
		root = none
	}
	on_game_start_after_lobby = on_game_start
	on_game_start_with_tutorial = on_game_start

	on_imprison = {
		root = character
		imprisoner = character
	}
	on_release_from_prison = on_imprison

	on_faith_created = {
		root = faith
		founder = character # may be unset
		old_faith = faith
		old_rite = rite
		diverged = bool # may be unset
	}
	on_faith_conversion = {
		root = character
		old_faith = faith
		old_rite = rite
		founder = character
	}
	on_faith_monthly = {
		root = faith
	}
	on_rite_change = {
		root = character
		old_faith = faith
		old_rite = rite
	}
	on_rite_created = {
		root = character
		old_faith = faith
		old_rite = rite
	}
	on_rite_updated = {
		root = rite
		changed_tenets_or_doctrines = bool # may be unset
		consume_rite_edit_token = bool # may be unset
		list = { added_tenets = tenet }
		list = { removed_tenets = tenet }
		list = { added_doctrines = doctrine }
		list = { removed_doctrines = doctrine }
		list = { changed_tenet_status = tenet }
	}
	on_rite_edited = {
		root = rite
	}
	on_rite_yearly = {
		root = rite
	}
	on_county_rite_change = {
		root = landed_title
		old_rite = rite
	}
	on_personal_tenet_gain = {
		root = character
		tenet = tenet
	}
	on_personal_tenet_loss = on_personal_tenet_gain
	on_faith_holy_site_added = {
		root = faith
		title = landed_title
		holy_site = holy_site # may be unset
		is_eminent_site = bool
		is_new_holy_site = bool
		actor = character # may be unset
	}
	on_faith_holy_site_removed = {
		root = faith
		title = landed_title
		holy_site = holy_site
		is_eminent_site = bool
		actor = character # may be unset
	}
	on_faith_holy_site_eminence_changed = on_faith_holy_site_removed
	on_character_holy_site_created = {
		root = character
		title = landed_title
		holy_site_type = holy_site_type
		faith = faith
		list = { artifacts = artifact }
	}
	on_clerical_region_faith_mismatch = {
		root = character
		title = landed_title
		county = landed_title
		reason = flag
		old_rite = rite # may be unset
	}
	on_challenger_removed = {
		root = character
		sponsor = landed_title
		title = landed_title
	}
	on_potential_great_holy_war_invalidation = {
		root = ghw
	}
	on_great_holy_war_invalidation = on_potential_great_holy_war_invalidation
	on_great_holy_war_countdown_end = on_potential_great_holy_war_invalidation
	on_great_holy_war_participant_replaced = {
		root = character
		great_holy_war = ghw
		replacement = character
	}

	yearly_global_pulse = {
		root = none
	}
	yearly_playable_pulse = {
		root = character
	}
	three_year_playable_pulse = yearly_playable_pulse
	five_year_playable_pulse = yearly_playable_pulse
	quarterly_playable_pulse = {
		root = character
		quarter = value
	}
	random_yearly_playable_pulse = yearly_playable_pulse
	random_yearly_everyone_pulse = yearly_playable_pulse
	five_year_everyone_pulse = yearly_playable_pulse
	three_year_pool_pulse = yearly_playable_pulse
	yearly_culture_pulse = {
		root = culture
	}
	three_yearly_culture_pulse = yearly_culture_pulse
	on_culture_era_changed = {
		root = culture
	}

	yearly_struggle_playable_pulse = {
		root = character
		struggle = struggle
	}
	five_year_struggle_playable_pulse = yearly_struggle_playable_pulse

	on_birthday = {
		root = character
	}

	on_title_destroyed = {
		root = character
		landed_title = landed_title
	}
	on_title_gain = {
		root = character
		title = landed_title
		previous_holder = character
		transfer_type = flag
	}
	on_title_gain_inheritance = on_title_gain
	on_title_gain_usurpation = on_title_gain
	on_term_ended = {
		root = character
		title = landed_title
		previous_holder = character
		new_holder = character
	}
	on_title_lost = {
		root = character
		title = landed_title
		new_holder = character
		transfer_type = flag
	}
	on_explicit_claim_gain = {
		root = character
		title = landed_title
		transfer_type = flag
	}
	on_explicit_claim_lost = {
		root = character
		title = landed_title
		transfer_type = flag
	}
	on_rank_up = on_explicit_claim_lost
	on_rank_down = on_explicit_claim_lost
	on_vassal_gained = {
		root = character
		vassal = character
		old_liege = character
		transfer_type = flag
	}
	on_baron_found_or_created_for_title = {
		root = character
		liege = character
		title = landed_title
	}
	on_realm_capital_change = {
		root = landed_title
		holder = character
		old_capital = landed_title # may be unset
		transfer_type = flag
	}

	on_travel_plan_movement = {
		root = character
	}
	on_travel_plan_arrival = on_travel_plan_movement
	on_travel_plan_start = on_travel_plan_movement
	on_travel_plan_complete = on_travel_plan_movement
	on_travel_plan_abort = on_travel_plan_movement
	on_travel_plan_cancel = on_travel_plan_movement

	on_travel_activity_complete = {
		root = character # TODO Verify
		travel_plan = travel_plan
	}
	on_travel_activity_invalidated = { 
		root = character # TODO Verify
		travel_plan = travel_plan
	}
	on_travel_activity_arrival_too_late = {
		root = character
		travel_plan = travel_plan
	}
	on_travel_activity_estimated_arrival_too_late = {
		root = character
		travel_plan = travel_plan
		estimated_arrival_diff_days = value
	}
	on_travel_leader_removed = {
		root = character
		travel_plan = travel_plan
		old_travel_leader = character
	}

	on_war_transferred = {
		root = character
		war = war
		defender = character
	}
	on_join_war_as_secondary = {
		root = character
		war = war
	}
	on_war_started = {
		root = casus_belli
		attacker = character
		defender = character
		claimant = character
		war = war # undocumented
		list = { target_titles = landed_title }
	}
	on_war_won_attacker = on_war_started
	on_war_won_defender = on_war_started
	on_war_white_peace = on_war_started
	on_war_invalidated = on_war_started

	on_hostage_taken = {
		root = character
		hostage = character
		warden = character
		home_court = character
	}
	on_hostage_released = on_hostage_taken
	on_hostage_invalidated = {
		root = character
		warden = character
		home_court = character
		imprisoner = character
		reason = flag
	}

	on_scheme_agent_discovered = {
		root = scheme
		agent = character
	}
	on_scheme_discovered = {
		root = scheme
	}
	on_scheme_opportunity_changed = {
		root = scheme
		old_value = value
		new_value = value
		scheme = scheme
	}

	on_influence_level_gain = {
		root = character
	}
	on_influence_level_loss = on_influence_level_gain
	on_piety_level_gain = on_influence_level_gain
	on_piety_level_loss = on_influence_level_gain
	on_prestige_level_gain = on_influence_level_gain
	on_prestige_level_loss = on_influence_level_gain

	on_player_select_destiny_setup = {
		root = character
		predecessor = character
		heir = character
	}
	on_player_select_destiny_confirmed = {
		root = character
		destiny_type_flag = flag
		previous_player_character = character
		previous_player_heir = character
	}

	on_domicile_moved = {
		root = domicile
		owner = character
	}
	on_domicile_building_started = {
		root = domicile
		owner = character
	}
	on_domicile_building_completed = on_domicile_building_started
	on_domicile_building_cancelled = on_domicile_building_started

	on_noble_family_title_created = {
		root = character
	}

	on_house_in_admin_realm_became_powerful = {
		root = dynasty_house
	}
	on_house_in_admin_realm_became_dominant = on_house_in_admin_realm_became_powerful

	on_liege_government_change = {
		root = character
	}
	on_vassal_change = {
		root = character
		old_liege = character
		transfer_type = flag
	}

	on_mercenary_company_hired = {
		root = mercenary_company
		employer = character
	}
	on_mercenary_company_dismissed = {
		root = mercenary_company
		old_employer = character
	}

	on_combat_unit_join_side = {
		root = combat_side
		army = army
	}
	on_combat_start = {
		root = combat
	}

	on_become_independent_after_grant_title_at_vassal_limit = {
		root = character
		actor = character
		recipient = character
		puppet_or_actor = character # undocumented
	}

	on_migration_travel_end = {
		root = character
		actor = character
		recipient = character
		target_title = landed_title
		domain = landed_title
	}
	on_migration_war_end = {
		root = character
		actor = character
		recipient = character
		target_title = landed_title
		domain = landed_title
		war = war
	}

	on_holding_razed = {
		root = character
		province = province
	}

	on_government_change = {
		root = character
		old_government = government_type
	}

	on_kurultai_succession_stable = {
		root = character
		was_kurultai = bool
		list = { kurultai_members = character }
		list = { obedient_kurultai = character }
		list = { disobedient_kurultai = character }
	}
	on_kurultai_succession_chaotic = on_kurultai_succession_stable

	on_raid_intent_invalidated = {
		root = army
		raider = character
	}

	on_county_auto_granted_to_herder = {
		root = landed_title
		actor = character
		recipient = character
	}

	on_great_district_rebuilt = {
		root = character
		province = province
	}

	on_primary_title_change = {
		root = character
		previous_title = landed_title
		transfer_type = flag
	}

	on_apply_inherited_confederation = {
		root = character
	}

	on_barter_action_start = {
		root = army
		barterer = character
		barony = landed_title
		county = landed_title
	}
	on_barter_action_completion = {
		root = army
		barterer = character
		barony = landed_title
		county = landed_title
		value = value
	}
	on_barter_action_weekly = on_barter_action_start

	on_house_relation_created = {
		root = house_relation
	}
	on_house_relation_level_changed = on_house_relation_created
	on_house_relation_destroyed = on_house_relation_created

	on_house_aspiration_upgraded = {
		root = character
		house = dynasty_house
	}
	on_house_aspiration_changed = on_house_aspiration_upgraded

	on_merit_level_gain = {
		root = character
	}
	on_merit_level_loss = on_merit_level_gain

	on_defeat_barter_army = {
		root = army
		barterer = character
		receiver = character
		barter_loot = value
	}
	on_barter_loot_delivered = {
		root = army
		barterer = character
		barter_loot = value
	}

	on_councillors_swapped = {
		root = character
		councillor = character
		councillor_liege = character
	}

	on_assembly_vote_started = {
		root = character
		proposer = character
		title = landed_title
		new_law = law
		current_law = law # may be unset
	}
	on_assembly_vote_ended = on_assembly_vote_started

	on_trade_route_created = {
		root = character
		trade_route = trade_route # may be unset
		trader = character # may be unset
	}
	on_trade_route_edited = {
		root = character
		trade_route = trade_route # may be unset
		trader = character # may be unset
		primary_good_changed = bool
	}
	on_trade_route_destroyed = {
		root = trade_route
		destroyer = character # may be unset
	}
	on_trader_assigned = {
		root = character
		trade_route = trade_route
	}
	on_trade_good_category_level_up = {
		root = landed_title
		trade_good_category_type = trade_good_category
	}
	on_trade_good_category_level_down = on_trade_good_category_level_up
	on_trade_monopoly_invalidated = {
		root = trade_monopoly
	}
	on_trade_monopoly_reactivated = on_trade_monopoly_invalidated
	on_market_changed_toll_level = {
		root = trade_market
		new_toll_level = toll_level
		old_toll_level = toll_level
	}
	on_toll_exception_changed = {
		root = trade_market
		new_toll_level = toll_level
		old_toll_level = toll_level
		character = character
	}
	on_toll_exception_ended = on_toll_exception_changed
";
