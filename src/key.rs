// SPDX-License-Identifier: GPL-3.0-only
fn on_map_key(
    game: &mut crate::game::Game<'_>,
    key: &str,
    action: mod_api::KeyAction,
    modifiers: u32,
) {
    use crate::game::minimap_compat::MapAccess;
    use ::map::runtime;
    if action != mod_api::KeyAction::Press
        || !game.native_window()
        || !game.map_on(runtime::MOD_ID)
        || runtime::text_input_active()
    {
        return;
    }
    if key != "key.keyboard.unknown" && game.mod_key(runtime::MOD_ID, "slime_map")
        .is_some_and(|(bound, mods)| bound == key && mods.bits & 7 == modifiers & 7)
        && game.playing() && game.mod_screen().is_none()
    {
        if game.map_option("slime_screen_on_key") == Some(0) {
            crate::game::reworked_maps::toggle_slime_overlay();
        } else if crate::game::reworked_maps::check_map_item(game, true) && game.mod_screen_open(runtime::MOD_ID) {
            runtime::request_screen(runtime::ScreenRequest::Slime);
        }
        return;
    }
    let chosen = [
        (runtime::WORLD_MAP_KEY, runtime::ScreenRequest::Map),
        (runtime::WAYPOINTS_KEY, runtime::ScreenRequest::Waypoints),
        ("create_waypoint", runtime::ScreenRequest::Create),
    ]
    .into_iter()
    .find(|(id, _)| {
        game.mod_key(runtime::MOD_ID, id)
            .is_some_and(|(bound, mods)| bound == key && mods.bits & 7 == modifiers & 7)
    });
    let Some((_, request)) = chosen else {
        return;
    };
    if game.mod_screen() == Some(runtime::MOD_ID) {
        // One meaning per key: M and N open their screen, or close it when it is the one open
        // (client.rs decides); R makes a waypoint in the world only, never at the map's pointer.
        if request != runtime::ScreenRequest::Create {
            runtime::request_screen(request);
        }
        return;
    }
    if !game.playing() || !crate::game::reworked_maps::check_map_item(game,matches!(request,runtime::ScreenRequest::Map)) {
        return;
    }
    if request == runtime::ScreenRequest::Create {
        // R makes the waypoint at once; no screen opens.
        crate::game::reworked_maps::create_waypoint_now(game);
        return;
    }
    if game.mod_screen_open(runtime::MOD_ID) {
        runtime::request_screen(request);
    }
}
