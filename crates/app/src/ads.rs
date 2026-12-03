use dioxus::prelude::*;

#[cfg(target_os = "ios")]
#[manganis::ffi("ios")]
extern "Swift" {
    pub type MediaManagerAds;
    pub fn attach(this: &MediaManagerAds, controller: u64);
    pub fn detach(this: &MediaManagerAds);
    pub type MediaManagerStorage;
    pub fn attach_storage(this: &MediaManagerStorage, controller: u64);
    pub fn detach_storage(this: &MediaManagerStorage);
}

/// UIKit resolves the scene delegate before mounting the first Dioxus component.
/// Load its Swift framework before UIApplicationMain rather than at bridge attach.
#[cfg(target_os = "ios")]
pub fn prepare_scene_lifecycle() {
    MediaManagerAds::new().expect("The iOS scene framework must load before launch");
}

#[component]
pub fn NativeAdBridge() -> Element {
    #[cfg(target_os = "ios")]
    let native = use_hook(|| {
        use dioxus::mobile::tao::platform::ios::WindowExtIOS;
        let plugin = MediaManagerAds::new().ok();
        if let Some(plugin) = &plugin {
            let controller = dioxus::mobile::window().window.ui_view_controller();
            if let Err(error) = attach(plugin, controller as u64) {
                eprintln!("iOS ad bridge unavailable: {error}");
            }
        }
        std::rc::Rc::new(plugin)
    });
    use_effect(|| {
        let _ = document::eval(include_str!("fullscreen-ad.js"));
        let _ = document::eval(include_str!("native-ad.js"));
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let _ = document::eval(include_str!("billing.js"));
    });
    use_drop(|| {
        let _ = document::eval(
            "window.mediaManagerBillingCleanup?.();window.mediaManagerAdCleanup?.();window.mediaManagerFullscreenCleanup?.()",
        );
    });
    #[cfg(target_os = "ios")]
    use_drop(move || {
        if let Some(plugin) = native.as_ref() {
            let _ = detach(plugin);
        }
    });
    rsx! {}
}

#[component]
pub fn BannerAdSlot(placement: &'static str) -> Element {
    rsx! {
        div { class:"native-ad-container banner-ad-container", style: "margin:0 0 24px",
            div { id: "native-ad-slot-{placement}", class: "native-ad-slot", style: "height:60px;min-width:0;position:relative", "aria-label": "Banner advertisement" }
            p { class: "hint native-ad-status", role: "status", "Advertisement loads when this section is visible." }
            button { r#type: "button", class: "secondary ad-retry", hidden: true, "Retry ad" }
            button { r#type: "button", class: "secondary ad-privacy", hidden: true, "Ad privacy options" }
        }
    }
}

/// Only native mobile builds offer rewards; entitlement is granted by SDK callbacks.
#[component]
pub fn AdPreferences() -> Element {
    rsx! {
        section {class:"settings-group",
            hr {class:"advertising-divider"}
            h2 {"Advertising"}
            if cfg!(any(target_os = "android", target_os = "ios")) {
                if cfg!(target_os = "ios") {
                    p {class:"hint","Remove all ads on iOS with a one-time App Store purchase. Restore on other iOS devices using the same Apple Account. No subscription."}
                } else {
                    p {class:"hint","Remove all ads on Android with a one-time Google Play purchase. Restore on other Android devices using the same Google Play account."}
                }
                div {class:"button-row billing-actions",
                    button {r#type:"button",class:"primary billing-buy",disabled:true,"Remove ads"}
                    button {r#type:"button",class:"secondary billing-restore",disabled:true,"Restore purchases"}
                }
                p {class:"hint billing-status",role:"status",if cfg!(target_os = "ios") {"Checking the App Store…"} else {"Checking Google Play…"}}
            }
            hr {class:"advertising-divider"}
            p {class:"hint","Watch an optional rewarded ad to hide all ads on this device for 30 minutes. Closing before earning the reward does not activate the benefit."}
            button {r#type:"button",class:"secondary ad-rewarded","Watch an ad — 30 minutes without ads"}
            p {class:"hint fullscreen-ad-status",role:"status","Checking ad availability…"}
            button {r#type:"button",class:"secondary ad-privacy",hidden:true,"Ad privacy options"}
        }
    }
}

pub fn rename_completed() {
    if cfg!(any(target_os = "android", target_os = "ios")) {
        let _ = document::eval("window.mediaManagerRenameAd?.()");
    }
}
