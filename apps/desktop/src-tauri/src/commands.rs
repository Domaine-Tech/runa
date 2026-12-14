use shared_types::{
    AccentPreset, AiConfig, AiRuntimeInfo, AppConfig, ApplyReplacementRequest, CorrectRequest,
    CustomTone, DiffSpan, HistoryConfig, HistoryEntry, Language, ModelProfileId, ModelProfileInfo,
    RunaError, ThemeMode, Tone, TranslateRequest, TriggerRuntimeInfo, UiConfig, UiDensity,
    UpdateStatus, WritingContext,
};
use shared_utils::{
    catalog_entry, clear_history_store, detect_language, detect_profile_from_path, load_history,
    model_catalog, model_display_name, model_path_for, record_history_entry,
    resolve_translate_target, save_config, word_diff,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{debug, info};

use crate::state::AppState;

#[tauri::command]
#[specta::specta]
pub async fn download_model(state: State<'_, AppState>) -> Result<(), RunaError> {
    let profile = {
        let cfg = state.config.read().await;
        if cfg.ai.model_profile == ModelProfileId::Legacy && cfg.ai.model_path.trim().is_empty() {
            ModelProfileId::Fast
        } else {
            cfg.ai.model_profile
        }
    };
    state.model_download.start_profile(profile)
}

#[tauri::command]
#[specta::specta]
pub async fn list_model_profiles(state: State<'_, AppState>) -> Result<Vec<ModelProfileInfo>, RunaError> {
    let active_path = state.config.read().await.ai.model_path.clone();
    let active_file = std::path::Path::new(&active_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");

    let mut list = Vec::with_capacity(model_catalog().len());
    for entry in model_catalog() {
        let installed = model_path_for(entry.id)
            .map(|p| p.is_file())
            .unwrap_or(false);
        list.push(ModelProfileInfo {
            id: entry.id,
            name: entry.name.to_string(),
            description: entry.description.to_string(),
            filename: entry.filename.to_string(),
            size_bytes: entry.size_bytes,
            recommended_vram_gb: entry.recommended_vram_gb,
            installed,
            active: active_file == entry.filename,
            recommended: entry.recommended,
        });
    }
    Ok(list)
}

#[tauri::command]
#[specta::specta]
pub async fn select_model_profile(
    state: State<'_, AppState>,
    profile: ModelProfileId,
) -> Result<String, RunaError> {
    let path = model_path_for(profile)?;
    if !path.is_file() {
        state.model_download.start_profile(profile)?;
        return Ok(String::new());
    }
    let path_str = path.display().to_string();
    {
        let mut ai = state.ai_config.write();
        ai.model_path = path_str.clone();
        ai.model_profile = profile;
    }
    state.persist_ai_from_mirror().await?;
    info!(profile = ?profile, model = catalog_entry(profile).filename, "profil modèle activé");
    Ok(path_str)
}

#[tauri::command]
#[specta::specta]
pub async fn download_model_profile(
    state: State<'_, AppState>,
    profile: ModelProfileId,
) -> Result<(), RunaError> {
    state.model_download.start_profile(profile)
}

#[tauri::command]
#[specta::specta]
pub async fn set_ai_preferences(
    state: State<'_, AppState>,
    french_typography: bool,
    prompt_lookup_speculation: bool,
    auto_rerun_on_option_change: bool,
) -> Result<AiConfig, RunaError> {
    let updated = {
        let mut ai = state.ai_config.write();
        ai.french_typography = french_typography;
        ai.prompt_lookup_speculation = prompt_lookup_speculation;
        ai.auto_rerun_on_option_change = auto_rerun_on_option_change;
        ai.clone()
    };
    state.persist_ai_from_mirror().await?;
    Ok(updated)
}

#[tauri::command]
#[specta::specta]
pub async fn get_ai_runtime_info(state: State<'_, AppState>) -> Result<AiRuntimeInfo, RunaError> {
    let ai = state.ai_config.read().clone();
    let active_profile = if ai.model_path.trim().is_empty() {
        ai.model_profile
    } else {
        detect_profile_from_path(&ai.model_path)
    };
    Ok(AiRuntimeInfo {
        llama_enabled: cfg!(feature = "llama"),
        gpu_compiled: cfg!(feature = "llama-vulkan"),
        gpu_available: state.ai.supports_gpu_offload(),
        active_model_name: model_display_name(&ai.model_path),
        active_profile,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn correct(
    state: State<'_, AppState>,
    text: String,
    tone: Tone,
    context: WritingContext,
    custom_tone_id: Option<String>,
) -> Result<u64, RunaError> {
    let generation_id = state.next_generation();
    state
        .ai
        .correct(CorrectRequest {
            text,
            tone,
            context,
            custom_tone_id,
            generation_id,
        })
        .await?;
    Ok(generation_id)
}

#[tauri::command]
#[specta::specta]
pub async fn translate(
    state: State<'_, AppState>,
    text: String,
    target: Language,
) -> Result<u64, RunaError> {
    let source = detect_language(&text);
    let resolved_target = resolve_translate_target(source, target);
    let generation_id = state.next_generation();
    state
        .ai
        .translate(TranslateRequest {
            text,
            source,
            target: resolved_target,
            generation_id,
        })
        .await?;
    Ok(generation_id)
}

#[tauri::command]
#[specta::specta]
pub async fn apply_replacement(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), RunaError> {
    let origin = state.last_origin.read().await.clone();
    let _req = ApplyReplacementRequest {
        text: text.clone(),
        origin: origin.clone(),
    };

    // 1. Écrire le presse-papiers (échec → popup reste visible).
    state.stack.clipboard.write_text(&text).await?;
    debug!(len = text.len(), "clipboard préparé pour remplacement");

    // 2. Masquer uniquement la fenêtre Runa réellement visible pour préserver le Z-order cible.
    let popup_was_visible = app
        .get_webview_window("popup")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    let main_was_visible = app
        .get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if popup_was_visible {
        if let Some(window) = app.get_webview_window("popup") {
            let _ = window.set_always_on_top(false);
            window.hide().map_err(|e| RunaError::Internal {
                message: format!("hide popup: {e}"),
            })?;
        }
    } else if main_was_visible
        && let Some(main_window) = app.get_webview_window("main")
    {
        let _ = main_window.minimize();
    }

    if popup_was_visible || main_was_visible {
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
    }

    // 3. Restaurer le focus sur la fenêtre d'origine et confirmer qu'elle est au premier plan.
    let restore_res = state.stack.focus.restore(&origin).await;
    let target_fg = if state.stack.clipboard.is_self_foreground() {
        false
    } else {
        restore_res.is_ok() || state.stack.focus.is_foreground(&origin).await
    };

    if !target_fg {
        let shortcut = if cfg!(target_os = "macos") {
            "Cmd+V"
        } else {
            "Ctrl+V"
        };
        info!(?restore_res, "fenêtre cible non au premier plan — repli presse-papiers");
        return Err(RunaError::InjectionFallback {
            message: format!(
                "fenêtre d’origine indisponible — texte copié, collez avec {shortcut}"
            ),
        });
    }

    // 4. Stabilisation post-focus (réactivation caret Electron/Chromium/Office/Wayland).
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    // 5. Injecter Ctrl+V / Cmd+V (avec attente de relâchement des touches utilisateur).
    match state.stack.injector.paste_clipboard().await {
        Ok(()) => Ok(()),
        Err(RunaError::InjectionFallback { message }) => {
            // S5-6 : ne jamais logger le contenu presse-papiers en info (message = motif OS).
            info!("injection refusée — repli presse-papiers (détail en debug)");
            debug!(%message, "InjectionFallback");
            Err(RunaError::InjectionFallback { message })
        }
        Err(err) => {
            info!(kind = "other", "injection échouée — repli presse-papiers");
            debug!(?err, "injection erreur");
            let shortcut = if cfg!(target_os = "macos") {
                "Cmd+V"
            } else {
                "Ctrl+V"
            };
            Err(RunaError::InjectionFallback {
                message: format!("injection refusée — texte copié, collez avec {shortcut} ({err})"),
            })
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn copy_text(state: State<'_, AppState>, text: String) -> Result<(), RunaError> {
    state.stack.clipboard.write_text(&text).await
}

#[tauri::command]
#[specta::specta]
pub async fn dismiss(app: AppHandle) -> Result<(), RunaError> {
    if let Some(window) = app.get_webview_window("popup") {
        window.hide().map_err(|e| RunaError::Internal {
            message: format!("hide popup: {e}"),
        })?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_inference(state: State<'_, AppState>) -> Result<(), RunaError> {
    state.ai.cancel().await
}

#[tauri::command]
#[specta::specta]
pub async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, RunaError> {
    Ok(state.config.read().await.clone())
}

/// Active / désactive le lancement au démarrage de la session OS.
#[tauri::command]
#[specta::specta]
pub async fn set_launch_at_login(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, RunaError> {
    {
        let mut config = state.config.write().await;
        config.launch_at_login = enabled;
        save_config(&config)?;
    }
    apply_autostart(&app, enabled)?;
    Ok(enabled)
}

pub(crate) fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), RunaError> {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| RunaError::Internal {
        message: format!("autostart: {e}"),
    })
}

/// Met à jour le thème UI, persiste le TOML et notifie toutes les fenêtres.
#[tauri::command]
#[specta::specta]
pub async fn set_ui_theme(
    app: AppHandle,
    state: State<'_, AppState>,
    theme_mode: ThemeMode,
    accent: AccentPreset,
    density: UiDensity,
    custom_accent_hex: Option<String>,
    font_family: Option<String>,
) -> Result<UiConfig, RunaError> {
    let ui = {
        let mut config = state.config.write().await;
        config.ui.theme_mode = theme_mode;
        config.ui.accent = accent;
        config.ui.density = density;
        config.ui.custom_accent_hex = custom_accent_hex;
        config.ui.font_family = font_family;
        save_config(&config)?;
        config.ui.clone()
    };
    app.emit("ui_theme_changed", &ui)
        .map_err(|e| RunaError::Internal {
            message: format!("emit ui_theme_changed: {e}"),
        })?;
    Ok(ui)
}

#[tauri::command]
#[specta::specta]
pub async fn set_ai_gpu_layers(
    state: State<'_, AppState>,
    n_gpu_layers: i32,
) -> Result<i32, RunaError> {
    {
        let mut ai = state.ai_config.write();
        ai.n_gpu_layers = n_gpu_layers;
    }
    state.persist_ai_from_mirror().await?;
    Ok(n_gpu_layers)
}

#[tauri::command]
#[specta::specta]
pub async fn set_inline_replace_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, RunaError> {
    {
        let mut config = state.config.write().await;
        config.trigger.inline_replace_mode = enabled;
        save_config(&config)?;
    }
    let _ = app.emit("inline_replace_mode_changed", enabled);
    Ok(enabled)
}

#[tauri::command]
#[specta::specta]
pub async fn save_custom_tone(
    state: State<'_, AppState>,
    tone: CustomTone,
) -> Result<Vec<CustomTone>, RunaError> {
    let tones = {
        let mut ai = state.ai_config.write();
        ai.custom_tones.retain(|t| t.id != tone.id);
        ai.custom_tones.push(tone);
        ai.custom_tones.clone()
    };
    state.persist_ai_from_mirror().await?;
    Ok(tones)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_custom_tone(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<CustomTone>, RunaError> {
    let tones = {
        let mut ai = state.ai_config.write();
        ai.custom_tones.retain(|t| t.id != id);
        ai.custom_tones.clone()
    };
    state.persist_ai_from_mirror().await?;
    Ok(tones)
}

#[tauri::command]
#[specta::specta]
pub async fn get_history() -> Result<Vec<HistoryEntry>, RunaError> {
    load_history()
}

#[tauri::command]
#[specta::specta]
pub async fn clear_history() -> Result<(), RunaError> {
    clear_history_store()
}

#[tauri::command]
#[specta::specta]
pub async fn save_history_entry(
    state: State<'_, AppState>,
    entry: HistoryEntry,
) -> Result<(), RunaError> {
    let (enabled, max_entries) = {
        let config = state.config.read().await;
        (config.history.enabled, config.history.max_entries)
    };
    if enabled {
        record_history_entry(entry, max_entries)?;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_history_config(
    state: State<'_, AppState>,
    history: HistoryConfig,
) -> Result<HistoryConfig, RunaError> {
    {
        let mut config = state.config.write().await;
        config.history = history.clone();
        save_config(&config)?;
    }
    Ok(history)
}

#[tauri::command]
#[specta::specta]
pub async fn word_diff_cmd(before: String, after: String) -> Result<Vec<DiffSpan>, RunaError> {
    Ok(word_diff(&before, &after))
}

#[tauri::command]
#[specta::specta]
pub async fn has_replace_origin(state: State<'_, AppState>) -> Result<bool, RunaError> {
    let origin = state.last_origin.read().await.clone();
    Ok(state.stack.focus.is_valid(&origin).await)
}

#[tauri::command]
#[specta::specta]
pub async fn get_update_status(state: State<'_, AppState>) -> Result<UpdateStatus, RunaError> {
    Ok(state.updater.current_status())
}

#[tauri::command]
#[specta::specta]
pub async fn check_for_update(app: AppHandle) -> Result<UpdateStatus, RunaError> {
    crate::updater::check_for_update_inner(&app, true).await
}

#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> Result<(), RunaError> {
    crate::updater::install_update_inner(&app).await
}

#[tauri::command]
#[specta::specta]
pub async fn get_trigger_runtime_info(
    state: State<'_, AppState>,
) -> Result<TriggerRuntimeInfo, RunaError> {
    Ok(state.trigger.runtime_info())
}

#[tauri::command]
#[specta::specta]
pub async fn set_trigger_window_ms(
    state: State<'_, AppState>,
    window_ms: u64,
) -> Result<u64, RunaError> {
    let clamped = window_ms.clamp(200, 800);
    {
        let mut config = state.config.write().await;
        config.trigger.sequence_window_ms = clamped;
        save_config(&config)?;
    }
    state.trigger.set_window_ms(clamped);
    Ok(clamped)
}

#[tauri::command]
#[specta::specta]
pub async fn set_linux_trigger_options(
    state: State<'_, AppState>,
    evdev_opt_in: bool,
    portal_shortcut: String,
) -> Result<TriggerRuntimeInfo, RunaError> {
    let normalized_shortcut = portal_shortcut.trim().to_string();
    if normalized_shortcut.is_empty() {
        return Err(RunaError::Config {
            message: "le raccourci portail ne peut pas être vide (ex. CTRL+SHIFT+SPACE)".into(),
        });
    }
    if platform_engine::linux_select::shortcut_is_ctrl_c(&normalized_shortcut) {
        return Err(RunaError::Config {
            message: format!(
                "raccourci portail interdit (avalerait la copie) : {normalized_shortcut}"
            ),
        });
    }
    {
        let mut config = state.config.write().await;
        config.trigger.linux_evdev_opt_in = evdev_opt_in;
        config.trigger.linux_portal_shortcut = normalized_shortcut.clone();
        save_config(&config)?;
    }
    info!(
        evdev_opt_in,
        shortcut = %normalized_shortcut,
        "options trigger Linux mises à jour"
    );
    state
        .trigger
        .reconfigure_linux(evdev_opt_in, normalized_shortcut)
        .await
}
