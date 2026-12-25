//! Generated Component Model glue only, no hand-written code: wit-bindgen's bindings for SolidCraft's
//! `panel-plugin` world (`wit/plugin.wit`) and the export of the plugin's `entry` and `ui-provider`. The generated code uses
//! `unsafe` for the component ABI, so this is the one module allowed it; everything the plugin does is in `guest`
//! and the rest of the crate, under `unsafe_code = "deny"`. Built for WebAssembly only.

#![allow(unsafe_code)]

wit_bindgen::generate!({ path: "../wit", world: "panel-plugin" });

use crate::guest::Plugin;

export!(Plugin);
