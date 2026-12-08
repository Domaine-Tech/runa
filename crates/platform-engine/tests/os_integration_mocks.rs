#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use platform_engine::clipboard::ClipboardImpulse;
use platform_engine::{
    ClipboardWatcher, PlatformStack, TextInjector, WindowFocus, create_trigger_engine,
};
use shared_types::{AppConfig, RunaError, ScreenPoint, WindowToken};
use tokio::sync::{RwLock, mpsc};

struct MockClipboard {
    content: Arc<RwLock<String>>,
    tx: Arc<RwLock<Option<mpsc::Sender<ClipboardImpulse>>>>,
}

#[async_trait]
impl ClipboardWatcher for MockClipboard {
    async fn start(&self, tx: mpsc::Sender<ClipboardImpulse>) -> Result<(), RunaError> {
        *self.tx.write().await = Some(tx);
        Ok(())
    }

    async fn stop(&self) -> Result<(), RunaError> {
        *self.tx.write().await = None;
        Ok(())
    }

    async fn read_text(&self) -> Result<String, RunaError> {
        Ok(self.content.read().await.clone())
    }

    async fn write_text(&self, text: &str) -> Result<(), RunaError> {
        *self.content.write().await = text.to_string();
        Ok(())
    }
}

struct MockFocus {
    restored: Arc<AtomicBool>,
}

#[async_trait]
impl WindowFocus for MockFocus {
    async fn capture_foreground(&self) -> Result<WindowToken, RunaError> {
        Ok(WindowToken::Windows { hwnd: 12345 })
    }

    async fn restore(&self, _token: &WindowToken) -> Result<(), RunaError> {
        self.restored.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn capture_caret(&self) -> Result<Option<ScreenPoint>, RunaError> {
        Ok(Some(ScreenPoint { x: 500, y: 300 }))
    }
}

struct MockInjector {
    paste_called: Arc<AtomicUsize>,
    fail_with_fallback: bool,
}

#[async_trait]
impl TextInjector for MockInjector {
    async fn paste_clipboard(&self) -> Result<(), RunaError> {
        self.paste_called.fetch_add(1, Ordering::SeqCst);
        if self.fail_with_fallback {
            Err(RunaError::InjectionFallback {
                message: "Wayland fallback — texte dans le presse-papiers".into(),
            })
        } else {
            Ok(())
        }
    }
}

#[tokio::test]
async fn test_trigger_double_impulse_fires_event() {
    let content = Arc::new(RwLock::new("Hello Runa".to_string()));
    let impulse_tx = Arc::new(RwLock::new(None));
    let clipboard = Box::new(MockClipboard {
        content: Arc::clone(&content),
        tx: Arc::clone(&impulse_tx),
    });
    let restored = Arc::new(AtomicBool::new(false));
    let focus = Box::new(MockFocus {
        restored: Arc::clone(&restored),
    });
    let paste_called = Arc::new(AtomicUsize::new(0));
    let injector = Box::new(MockInjector {
        paste_called: Arc::clone(&paste_called),
        fail_with_fallback: false,
    });

    let stack = Arc::new(PlatformStack {
        clipboard,
        focus,
        injector,
    });

    let mut config = AppConfig::default();
    config.trigger.sequence_window_ms = 400;
    config.trigger.required_hits = 2;

    let engine = create_trigger_engine(stack, config);
    let mut rx = engine.subscribe();

    engine.start().await.expect("start trigger engine");

    // Émettre 2 impulsions
    {
        let tx_guard = impulse_tx.read().await;
        let tx = tx_guard.as_ref().expect("tx available");
        tx.send(ClipboardImpulse::clipboard(None)).await.unwrap();
    }

    tokio::time::sleep(Duration::from_millis(50)).await;

    {
        let tx_guard = impulse_tx.read().await;
        let tx = tx_guard.as_ref().expect("tx available");
        tx.send(ClipboardImpulse::clipboard(None)).await.unwrap();
    }

    // Attendre l'événement hydraté (après la preview)
    let mut hydrated_event = None;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(600);
    while tokio::time::Instant::now() < deadline {
        if let Ok(event) = rx.try_recv()
            && !event.is_preview
        {
            hydrated_event = Some(event);
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert!(
        hydrated_event.is_some(),
        "TriggerEvent hydraté attendu après 2 impulsions"
    );
    let evt = hydrated_event.unwrap();
    assert_eq!(evt.clipboard_text, "Hello Runa");
    assert_eq!(evt.origin, WindowToken::Windows { hwnd: 12345 });
    assert_eq!(evt.caret, Some(ScreenPoint { x: 500, y: 300 }));

    engine.stop().await.expect("stop trigger engine");
}

#[tokio::test]
async fn test_immediate_portal_shortcut_fires_single_hit() {
    let content = Arc::new(RwLock::new("Portal text".to_string()));
    let impulse_tx = Arc::new(RwLock::new(None));
    let clipboard = Box::new(MockClipboard {
        content: Arc::clone(&content),
        tx: Arc::clone(&impulse_tx),
    });
    let restored = Arc::new(AtomicBool::new(false));
    let focus = Box::new(MockFocus {
        restored: Arc::clone(&restored),
    });
    let paste_called = Arc::new(AtomicUsize::new(0));
    let injector = Box::new(MockInjector {
        paste_called: Arc::clone(&paste_called),
        fail_with_fallback: false,
    });

    let stack = Arc::new(PlatformStack {
        clipboard,
        focus,
        injector,
    });

    let config = AppConfig::default();
    let engine = create_trigger_engine(stack, config);
    let mut rx = engine.subscribe();

    engine.start().await.expect("start trigger engine");

    // 1 impulsion immédiate (portail GlobalShortcuts)
    {
        let tx_guard = impulse_tx.read().await;
        let tx = tx_guard.as_ref().expect("tx available");
        tx.send(ClipboardImpulse::immediate()).await.unwrap();
    }

    let mut hydrated_event = None;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(400);
    while tokio::time::Instant::now() < deadline {
        if let Ok(event) = rx.try_recv()
            && !event.is_preview
        {
            hydrated_event = Some(event);
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert!(
        hydrated_event.is_some(),
        "TriggerEvent hydraté attendu sur impulsion immédiate"
    );
    engine.stop().await.expect("stop trigger engine");
}

#[tokio::test]
async fn test_injection_fallback_handling() {
    let injector_success = MockInjector {
        paste_called: Arc::new(AtomicUsize::new(0)),
        fail_with_fallback: false,
    };
    assert!(injector_success.paste_clipboard().await.is_ok());

    let injector_fallback = MockInjector {
        paste_called: Arc::new(AtomicUsize::new(0)),
        fail_with_fallback: true,
    };
    let res = injector_fallback.paste_clipboard().await;
    assert!(matches!(res, Err(RunaError::InjectionFallback { .. })));
}

#[tokio::test]
async fn test_focus_token_validity() {
    let focus = MockFocus {
        restored: Arc::new(AtomicBool::new(false)),
    };
    let win_tok = WindowToken::Windows { hwnd: 12345 };
    let lin_tok = WindowToken::Linux {
        pid: 4242,
        window_id: Some(0x1200001),
    };
    assert!(focus.is_valid(&win_tok).await);
    assert!(focus.is_foreground(&win_tok).await);
    assert!(focus.is_valid(&lin_tok).await);
    assert!(focus.is_foreground(&lin_tok).await);
    assert!(!focus.is_valid(&WindowToken::Unknown).await);
    assert!(!focus.is_foreground(&WindowToken::Unknown).await);
}
