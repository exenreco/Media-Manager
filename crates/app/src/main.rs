#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod ads;
mod backend;
mod branding;
#[cfg(any(target_os = "macos", windows))]
mod desktop_pro;
mod library_tools;
mod media_player;
mod menus;
#[cfg(any(target_os = "android", target_os = "ios", test))]
mod mobile_storage;
mod notifications;
mod onboarding;
mod pairing;
mod poster;
mod preview;
mod profiles;
#[cfg(any(target_os = "macos", windows, test))]
mod rename_quota;
mod session;
#[cfg(not(any(
    target_os = "android",
    target_os = "ios",
    all(target_os = "macos", feature = "mac-app-store")
)))]
mod updates;
mod walkthrough;
mod workspace;

use backend::Connection;
use dioxus::prelude::*;
use tv_manager_core::{
    rename::{episode_name, RenamePlan, TaskStatus},
    PlanRequest, Source,
};

const CSS: &str = concat!(
    include_str!("style.css"),
    "\n",
    include_str!("workspace.css"),
    "\n",
    include_str!("welcome.css"),
    "\n",
    include_str!("mobile-typography.css"),
    "\n",
    include_str!("preview-sheet.css"),
    "\n",
    include_str!("menu-sheet.css"),
    "\n",
    include_str!("walkthrough.css"),
    "\n",
    include_str!("foldable.css"),
    "\n",
    include_str!("mobile-scroll.css")
);

fn workspace_styles() -> std::borrow::Cow<'static, str> {
    // These paired breakpoints select navigation modes, not device sizes.
    // Native mobile keeps the footer and single-panel workspace on tablets and
    // in landscape, while desktop/web retain responsive window navigation.
    if cfg!(any(target_os = "android", target_os = "ios")) {
        CSS.replace("(max-width:760px)", "(min-width:0px)")
            .replace("(min-width:761px)", "(max-width:0px)")
            .into()
    } else {
        CSS.into()
    }
}

#[component]
fn DesktopProSettings() -> Element {
    #[cfg(any(target_os = "macos", windows))]
    return rsx! { hr {class:"desktop-pro-divider"} desktop_pro::ProPanel {} };
    #[cfg(not(any(target_os = "macos", windows)))]
    rsx! {}
}

#[derive(Clone, Copy)]
struct PanelDrag {
    right: bool,
    x: f64,
    width: f64,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Form {
    name: String,
    year: String,
    season: String,
    movie: bool,
    plex: bool,
    jellyfin: bool,
    folder: String,
    source: String,
    key: String,
    custom: String,
    titles: String,
    guide: String,
    template: String,
    download_posters: bool,
    options: tv_manager_core::LibraryOptions,
}
impl Default for Form {
    fn default() -> Self {
        Self {
            name: String::new(),
            year: String::new(),
            season: String::new(),
            movie: false,
            plex: false,
            jellyfin: false,
            folder: String::new(),
            source: "tvmaze".into(),
            key: String::new(),
            custom: String::new(),
            titles: String::new(),
            guide: String::new(),
            template: "{Series Name} - S{Season:02d}E{Episode:02d}".into(),
            download_posters: false,
            options: tv_manager_core::LibraryOptions {
                companions: true,
                absolute_start: 1,
                ..Default::default()
            },
        }
    }
}
impl Form {
    fn request(&self) -> anyhow::Result<PlanRequest> {
        let season = if self.movie {
            None
        } else if self.season.trim().is_empty() {
            // Untagged manual titles and sequences describe one season.
            matches!(self.source.as_str(), "manual" | "batch").then_some(1)
        } else {
            Some(
                self.season
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| anyhow::anyhow!("Enter a valid season number"))?,
            )
        };
        let year = if self.year.trim().is_empty() {
            None
        } else {
            Some(
                self.year
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| anyhow::anyhow!("Enter a valid year"))?,
            )
        };
        let source = match self.source.as_str() {
            "tmdb" => Source::Tmdb {
                key: self.options.tmdb_key.clone(),
            },
            "omdb" => Source::Omdb {
                key: self.key.clone(),
            },
            "custom" => Source::Custom {
                base_url: self.custom.clone(),
                key: self.key.clone(),
            },
            "manual" => Source::Manual {
                titles: self.titles.clone(),
            },
            "batch" => Source::Batch {
                template: self.template.clone(),
            },
            "web" => Source::Web {
                url: self.guide.clone(),
            },
            _ => Source::TvMaze,
        };
        Ok(PlanRequest {
            folder: self.folder.clone(),
            name: self.name.clone(),
            year,
            season,
            movie: self.movie,
            plex: self.plex,
            jellyfin: self.jellyfin,
            source,
            download_posters: false,
            options: self.options.clone(),
        })
    }
}

#[component]
fn MobileStorageBridge() -> Element {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return rsx! { mobile_storage::Bridge {} };
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    rsx! {}
}

fn main() {
    #[cfg(target_os = "ios")]
    ads::prepare_scene_lifecycle();
    #[cfg(all(
        feature = "desktop",
        not(any(target_os = "android", target_os = "ios"))
    ))]
    dioxus::LaunchBuilder::desktop()
        .with_cfg(branding::desktop_config())
        .launch(App);
    #[cfg(not(all(
        feature = "desktop",
        not(any(target_os = "android", target_os = "ios"))
    )))]
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Keep native storage attached across the splash/workspace transition.
    // WebKit rejects a second handler registered before the old scope drops.
    rsx! {
        MobileStorageBridge {}
        WorkspaceApp {}
    }
}

#[component]
fn WorkspaceApp() -> Element {
    #[cfg(any(target_os = "macos", windows))]
    use_hook(desktop_pro::initialize);
    let mut resume = use_signal(|| None::<session::Session>);
    let mut persistence_ready = use_signal(|| false);
    let mut tour = use_signal(|| None::<usize>);
    let mut form = use_signal(Form::default);
    let mut connection = use_signal(Connection::default);
    let mut plan = use_signal(|| None::<RenamePlan>);
    let mut library_inventory = use_signal(|| None::<RenamePlan>);
    let mut loading_library = use_signal(|| false);
    let mut snapshot = use_signal(|| None::<(Form, Connection)>);
    let mut busy = use_signal(|| false);
    let mut refreshing = use_signal(|| false);
    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(target_os = "macos", feature = "mac-app-store")
    )))]
    let updater = updates::use_updater();
    let mut message = use_signal(String::new);
    let mut persistence_error = use_signal(String::new);
    let mut confirming = use_signal(|| false);
    let mut consumed = use_signal(|| false);
    let mut selected = use_signal(|| None::<usize>);
    let mut selected_artwork = use_signal(|| None::<poster::Selection>);
    let mut artwork_inventory = use_signal(Vec::<tv_manager_core::artwork::Poster>::new);
    let mut search = use_signal(String::new);
    let mut downloading_posters = use_signal(|| false);
    let mut show_ordering = use_signal(|| false);
    let mut show_api = use_signal(|| false);
    let mut show_notifications = use_signal(|| false);
    let mut show_downloads = use_signal(|| false);
    let mut show_mobile_welcome =
        use_signal(|| cfg!(any(target_os = "android", target_os = "ios")));
    let mut notification_history = use_signal(Vec::<notifications::Entry>::new);
    use_context_provider(|| notification_history);
    use_effect(move || {
        let current = message();
        if !current.trim().is_empty() {
            notifications::record(&mut notification_history.write(), current);
        }
    });
    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(target_os = "macos", feature = "mac-app-store")
    )))]
    use_effect(move || {
        let current = (updater.status)();
        if !current.trim().is_empty() {
            notifications::record(&mut notification_history.write(), current);
        }
    });
    let mut left_width = use_signal(|| 340.0f64);
    let mut right_width = use_signal(|| 300.0f64);
    let mut active_panel = use_signal(|| "welcome");
    let workspace_open = use_memo(move || onboarding::requires_library(active_panel()));
    let (navigate, mut connection_notice) =
        onboarding::use_navigation(connection, active_panel, busy);
    use_effect(move || {
        let entry = match connection_notice() {
            onboarding::Notice::Required(error) => Some(format!("Connection required: {error}")),
            onboarding::Notice::Connected => Some("Library connected.".to_string()),
            onboarding::Notice::MatchSelected(title) => Some(format!("{title} selected.")),
            _ => None,
        };
        if let Some(entry) = entry {
            notifications::record(&mut notification_history.write(), entry);
        }
    });
    let mut drag = use_signal(|| None::<PanelDrag>);
    let mut splash_visible = use_signal(|| {
        cfg!(any(
            feature = "desktop",
            target_os = "android",
            target_os = "ios"
        ))
    });
    let mut startup_progress = use_signal(|| 10u8);
    let mut splash_artwork_ready = use_signal(|| false);
    use_future(move || async move {
        // Yield to the first render so the splash can paint before disk/decryption work.
        tokio::task::yield_now().await;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if let Err(error) = mobile_storage::initialize_settings().await {
            message.set(format!("Could not open app settings: {error:#}"));
            persistence_ready.set(true);
        }
        let saved = tokio::task::spawn_blocking(session::load).await;
        match saved {
            Ok(Ok(previous)) => {
                persistence_ready.set(previous.is_none());
                resume.set(previous);
            }
            _ => {
                message.set(
                    "The previous workspace could not be read. You can start a new workspace."
                        .into(),
                );
                persistence_ready.set(true);
            }
        }
        startup_progress.set(70);
        if splash_visible() {
            while !splash_artwork_ready() {
                tokio::time::sleep(std::time::Duration::from_millis(16)).await;
            }
        }
        startup_progress.set(100);
        // Let the completed bar paint before switching to the dashboard.
        if splash_visible() {
            let hold = if cfg!(any(target_os = "android", target_os = "ios")) {
                900
            } else {
                1800
            };
            tokio::time::sleep(std::time::Duration::from_millis(hold)).await;
            if splash_visible() {
                branding::finish_splash();
                splash_visible.set(false);
            }
        }
    });

    // Keep a nonreactive latest snapshot for shutdown and debounce disk writes.
    let latest_session =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<session::Session>)));
    let pending_save =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<dioxus::core::Task>)));
    let autosave_latest = latest_session.clone();
    use_effect(move || {
        let state = session::Session::new(
            form(),
            connection(),
            left_width(),
            right_width(),
            plan.read().is_some(),
        );
        if !persistence_ready() {
            return;
        }
        if !state.has_work() && autosave_latest.borrow().is_none() {
            return;
        }
        *autosave_latest.borrow_mut() = Some(state.clone());
        if let Some(task) = pending_save.borrow_mut().take() {
            task.cancel();
        }
        *pending_save.borrow_mut() = Some(spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            match session::save(&state) {
                Ok(()) => persistence_error.set(String::new()),
                Err(_) => persistence_error.set(
                    "Workspace settings could not be saved. Check access to the app data folder."
                        .into(),
                ),
            }
        }));
    });
    use_drop(move || {
        if let Some(state) = latest_session.borrow().as_ref() {
            let _ = session::save(state);
        }
    });

    // File discovery uses only the connection and subfolder, never metadata fields.
    let library_context = use_memo(move || (connection(), form().folder));
    let mut loaded_library = use_signal(|| None::<(Connection, String)>);
    let pending_library =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<dioxus::core::Task>)));
    use_effect(move || {
        let context = library_context();
        let blocked = tour().is_some() || busy() || !persistence_ready() || resume.read().is_some();
        let open = workspace_open();
        if let Some(task) = pending_library.borrow_mut().take() {
            task.cancel();
        }
        loading_library.set(false);
        if blocked || !open || loaded_library.peek().as_ref() == Some(&context) {
            return;
        }
        let same_folder = loaded_library
            .peek()
            .as_ref()
            .is_some_and(|(c, folder)| *c == context.0 && *folder == context.1);
        if !same_folder {
            plan.set(None);
            snapshot.set(None);
            library_inventory.set(None);
            selected.set(None);
        }
        loading_library.set(true);
        *pending_library.borrow_mut() = Some(spawn(async move {
            let result = context.0.inventory(&context.1).await;
            if *library_context.peek() != context {
                return;
            }
            match result {
                Ok(files) => {
                    loaded_library.set(Some(context.clone()));
                    let has_preview = plan.peek().as_ref().is_some_and(|p| !p.inventory)
                        && snapshot
                            .peek()
                            .as_ref()
                            .is_some_and(|(f, c)| *f == *form.peek() && *c == context.0);
                    if !has_preview {
                        selected.set(None);
                        plan.set(Some(files.clone()));
                    }
                    library_inventory.set(Some(files));
                }
                Err(error) => message.set(format!("Could not load library files: {error:#}")),
            }
            loading_library.set(false);
        }));
    });

    // Debounce edits without disabling the form. Cancelling superseded tasks prevents
    // older provider responses from replacing a preview for newer details.
    let pending_preview =
        use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<dioxus::core::Task>)));
    use_effect(move || {
        let f = form();
        let c = connection();
        let open = workspace_open();
        let blocked = tour().is_some()
            || busy()
            || loading_library()
            || confirming()
            || !persistence_ready()
            || resume.read().is_some();
        if let Some(task) = pending_preview.borrow_mut().take() {
            task.cancel();
        }
        refreshing.set(false);
        if !open || blocked {
            return;
        }
        if f.name.trim().is_empty()
            && plan.peek().as_ref().is_some_and(|p| p.inventory)
            && !*consumed.peek()
        {
            return;
        }
        if snapshot
            .peek()
            .as_ref()
            .is_some_and(|(previous_form, previous_connection)| {
                *previous_form == f && *previous_connection == c
            })
            && (plan.peek().is_some() || *consumed.peek())
        {
            return;
        }
        refreshing.set(true);
        *pending_preview.borrow_mut() = Some(spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
            if f.name.trim().is_empty() {
                if *consumed.peek() {
                    match c.inventory(&f.folder).await {
                        Ok(files) if *form.peek() == f && *connection.peek() == c => {
                            library_inventory.set(Some(files))
                        }
                        Ok(_) => {
                            refreshing.set(false);
                            return;
                        }
                        Err(error) => {
                            message.set(format!("Could not refresh library files: {error:#}"));
                            refreshing.set(false);
                            return;
                        }
                    }
                    consumed.set(false);
                }
                plan.set(library_inventory.peek().clone());
                snapshot.set(None);
                selected.set(None);
                message.set("Browse your files now. Add Details when you want matching and rename suggestions.".into());
                refreshing.set(false);
                return;
            }
            let request = match f.request() {
                Ok(request) => request,
                Err(error) => {
                    if let Ok(files) = c.inventory(&f.folder).await {
                        if *form.peek() == f && *connection.peek() == c {
                            library_inventory.set(Some(files.clone()));
                            plan.set(Some(files));
                            snapshot.set(None);
                            selected.set(None);
                        }
                    }
                    message.set(error.to_string());
                    refreshing.set(false);
                    return;
                }
            };
            message.set("Refreshing preview…".into());
            let result = c.preview(&request).await;
            if *form.peek() != f || *connection.peek() != c {
                refreshing.set(false);
                return;
            }
            match result {
                Ok(preview) => {
                    selected.set(None);
                    plan.set(Some(preview));
                    snapshot.set(Some((f, c)));
                    consumed.set(false);
                    message
                        .set("Preview updated. Review every destination before applying.".into());
                }
                Err(error) => {
                    if let Ok(files) = c.inventory(&f.folder).await {
                        if *form.peek() == f && *connection.peek() == c {
                            library_inventory.set(Some(files.clone()));
                            plan.set(Some(files));
                            snapshot.set(None);
                            selected.set(None);
                        }
                    }
                    message.set(format!("Files remain available. Rename preview: {error:#}"));
                }
            }
            refreshing.set(false);
        }));
    });

    let browsing = plan.read().as_ref().is_none_or(|p| p.inventory);
    let changed = !browsing
        && snapshot
            .read()
            .as_ref()
            .is_some_and(|(f, c)| *f != *form.read() || *c != *connection.read());
    let rows = plan
        .read()
        .as_ref()
        .map(|p| p.tasks.clone())
        .unwrap_or_default();
    let missing = plan
        .read()
        .as_ref()
        .map(|p| p.missing.clone())
        .unwrap_or_default();
    let ready = rows
        .iter()
        .filter(|t| t.status == TaskStatus::Ready)
        .count();
    let conflict = rows.iter().any(|t| t.status == TaskStatus::Conflict);
    let posters = plan
        .read()
        .as_ref()
        .map(|p| p.posters.clone())
        .unwrap_or_default();
    let poster_count = posters
        .iter()
        .filter(|p| p.status == TaskStatus::Ready)
        .count();
    let can_apply = (ready > 0 || poster_count > 0)
        && !browsing
        && !conflict
        && !changed
        && !busy()
        && !refreshing()
        && !consumed();
    let form_value = form.read().clone();
    let connection_value = connection.read().clone();
    let preview_request = snapshot
        .read()
        .as_ref()
        .and_then(|(f, _)| f.request().ok())
        .unwrap_or_else(|| PlanRequest {
            movie: form_value.movie,
            ..Default::default()
        });
    let preview_show = plan
        .read()
        .as_ref()
        .map(|p| p.show.clone())
        .unwrap_or_default();
    let groups = preview::group_by_season(&rows, &missing, preview_request.movie);
    let artwork_stale = snapshot.read().as_ref().is_some_and(|(f, _)| {
        f.name != form_value.name
            || f.year != form_value.year
            || f.source != form_value.source
            || f.season != form_value.season
            || f.movie != form_value.movie
            || f.key != form_value.key
            || f.custom != form_value.custom
            || f.options.selected_id != form_value.options.selected_id
            || f.options.tmdb_key != form_value.options.tmdb_key
    });
    let artwork = if artwork_stale {
        Default::default()
    } else {
        preview_show.artwork.clone()
    };
    let seasons: std::collections::BTreeSet<_> = if artwork_stale {
        Default::default()
    } else {
        preview_show.episodes.iter().map(|e| e.season).collect()
    };
    let pending_resume = resume.read().clone();

    if splash_visible() {
        return rsx! {
            branding::Splash { progress: startup_progress(), onartworkready: move |_| splash_artwork_ready.set(true), oncontinue: move |_| {
            branding::finish_splash();
            splash_visible.set(false);
        } } };
    }

    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(target_os = "macos", feature = "mac-app-store")
    )))]
    let updates_panel = rsx! { updates::UpdatePanel {updater,blocked:busy() || refreshing() || downloading_posters() || confirming()} };
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let updates_panel = rsx! {};
    #[cfg(all(target_os = "macos", feature = "mac-app-store"))]
    let updates_panel = rsx! { section { h2 {"App updates"} p {class:"hint", "Updates are delivered by the Mac App Store."} } };
    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(target_os = "macos", feature = "mac-app-store")
    )))]
    let update_notice =
        rsx! { updates::UpdateNotice {updater,onopen:move |_|active_panel.set("settings")} };
    #[cfg(any(
        target_os = "android",
        target_os = "ios",
        all(target_os = "macos", feature = "mac-app-store")
    ))]
    let update_notice = rsx! {};
    rsx! {
        style { "{workspace_styles()}" }
        {update_notice}
        walkthrough::Walkthrough {tour, active:active_panel, ready:persistence_ready() && resume.read().is_none() && !busy() && !show_mobile_welcome()}
        if show_mobile_welcome() {
            menus::SheetDialog {id:"mobile-welcome-dialog",title:"Welcome",onclose:move |_|show_mobile_welcome.set(false),
                onboarding::WelcomeIntro {}
            }
        }
        if cfg!(any(target_os = "android", target_os = "ios")) { ads::NativeAdBridge {} }
        onboarding::ConnectionIsland {notice:connection_notice,active:active_panel,onlibrary:move |_|navigate.call("preview")}
        main {inert:matches!(connection_notice(),onboarding::Notice::Required(_) | onboarding::Notice::MatchSelected(_)).then_some(""), "data-view":active_panel(), "data-utility-sidebar":(show_api() || show_notifications()).to_string(), "data-media-selected":(matches!(active_panel(),"preview"|"inspector"|"posters") && if active_panel()=="posters" {selected_artwork().is_some()}else{selected().is_some_and(|index| plan.read().as_ref().is_some_and(|p| p.tasks.get(index).is_some()))}).to_string(), class: if cfg!(target_os = "ios") { "mobile-app ios-app" } else if cfg!(target_os = "android") { "mobile-app" } else { "desktop-app" },
            onpointermove: move |e| {
                if let Some(start) = drag() {
                    let delta = e.client_coordinates().x - start.x;
                    if start.right { right_width.set((start.width - delta).clamp(260.0, 480.0)); }
                    else { left_width.set((start.width + delta).clamp(280.0, 520.0)); }
                }
            },
            onpointerup: move |_| { if drag().is_some() { drag.set(None); } },
            onpointercancel: move |_| drag.set(None),
            workspace::Titlebar {form,onapi:move |_|{show_notifications.set(false);show_api.set(true);},onnotifications:move |_|{show_api.set(false);show_notifications.set(true);},onwalkthrough:move |_|tour.set(Some(0)),disabled:busy() || confirming() || resume.read().is_some(),context:match active_panel(){"welcome"=>"Get Started","health"=>"Health","settings"=>"Settings","preview"|"inspector"|"posters"=>"Library",_=>"Details"}}
            if cfg!(not(any(target_os="android",target_os="ios"))) {workspace::ResizeEdges {}}
            workspace::Navigation {active:active_panel,onnavigate:move|target|navigate.call(target)}
            div { class: "layout", "data-active-panel": active_panel(), style: "--left-width:{left_width}px;--right-width:{right_width}px;",
                section {class:"panel controls welcome-panel",id:"welcome-screen","aria-label":"Welcome and library connection",
                    div {class:"welcome-columns",
                        div {class:"welcome-inline-intro", onboarding::WelcomeIntro {}}
                        div {class:"welcome-settings",
                        if cfg!(any(target_os = "android", target_os = "ios")) {ads::BannerAdSlot {placement:"welcome"}}
                        div {class:"welcome-connection",
                            fieldset {disabled:busy() || confirming() || resume.read().is_some(),
                        section { class: "settings-group connect-group",
                        h2 { id:"welcome-connection-title",tabindex:"-1","Connect your library" }
                        workspace::ConnectionTabs {connection}
                        div {id:"connection-remote-panel",class:"connection-tab-panel",role:"tabpanel","aria-labelledby":"connection-remote-tab",hidden:!connection_value.remote,
                            label { "Server URL" input { r#type: "url", value: "{connection_value.url}",
                                oninput: move |e| connection.write().url = e.value() } }
                            label { "Bearer token" input { r#type: "password", value: "{connection_value.token}", autocomplete: "off",
                                oninput: move |e| connection.write().token = e.value() } }
                            workspace::SubfolderOption {form,remote:true}
                            library_tools::Pairing {connection,form,busy,message}
                        }
                        div {id:"connection-local-panel",class:"connection-tab-panel",role:"tabpanel","aria-labelledby":"connection-local-tab",hidden:connection_value.remote,
                            workspace::FieldHelp {label:"Media root",input_id:"media-root",details:"The main folder containing your media library. On desktop, enter its absolute path or browse for a folder. On Android and iOS, use Browse folder to grant access through the system picker. Only the selected folder and its contents are accessible."}
                            div {class:"media-root-row",
                                input {id:"media-root",value:"{connection_value.root}",placeholder:"Select a folder or enter its absolute path",readonly:cfg!(any(target_os="android",target_os="ios")),oninput:move |e|connection.write().root=e.value()}
                        if !connection_value.remote {
                            if cfg!(any(target_os = "android", target_os = "ios")) {
                                button { class: "secondary", "data-tour":"browse-folder", onclick: move |_| {
                                    #[cfg(any(target_os = "android", target_os = "ios"))]
                                    spawn(async move {
                                        match mobile_storage::pick().await {
                                            Ok(root) => { connection.write().root = root; message.set("Media folder selected. Choose Manage Library to continue.".into()); }
                                            Err(error) => message.set(error.to_string()),
                                        }
                                    });
                                }, workspace::Icon {name:"folder"} "Browse folder" }
                            } else {
                                button { class: "secondary", "data-tour":"browse-folder", onclick: move |_| {
                                    #[cfg(all(feature = "desktop", not(any(target_os = "android", target_os = "ios"))))]
                                    {
                                        let parent = dioxus::desktop::window();
                                        spawn(async move {
                                            if let Some(folder) = rfd::AsyncFileDialog::new()
                                                .set_parent(parent.window.as_ref())
                                                .set_title("Choose your media folder")
                                                .pick_folder().await {
                                                connection.write().root = folder.path().to_string_lossy().into();
                                            }
                                        });
                                    }
                                }, workspace::Icon {name:"folder"} "Browse folder" }
                            }
                        }
                            }
                            workspace::SubfolderOption {form,remote:false}
                        }
                        }
                                button {class:"primary welcome-continue",onclick:move|_|navigate.call("naming"),if busy(){"Checking…"}else{"Manage Library →"}}
                            }
                        }
                    }
                }
                    }
                section { class: "panel controls left-panel", id: "library-settings", "aria-label": "Workspace details", "aria-busy":(busy() || refreshing()).to_string(),
                    if busy() || refreshing() {workspace::PageSpinner {label:if refreshing(){"Updating preview…"}else{"Working…"}}}
                    fieldset { disabled: busy() || confirming() || resume.read().is_some(),
                        section { class: "settings-group naming-group",
                        if cfg!(any(target_os = "android", target_os = "ios")) {ads::BannerAdSlot {placement:"details"}}
                        h2 { if form_value.movie { "Movie Details" } else { "TV Show Details" } }
                        label { if form_value.movie { "Movie title" } else { "Series name" }
                            input { value: "{form_value.name}", placeholder: "Enter a title", oninput: move |e| { let mut f=form.write(); f.name=e.value(); f.options.selected_id.clear(); f.options.poster_override=None; f.options.season_overrides.clear(); } }
                        }
                        div { class: "pair",
                            label { "Year (optional)" input { r#type: "number", min: "1800", max: "9999", value: "{form_value.year}",
                                oninput: move |e| { let mut f=form.write(); f.year=e.value(); f.options.selected_id.clear(); f.options.poster_override=None; f.options.season_overrides.clear(); } } }
                            if !form_value.movie {
                                label { "Season (optional)" input { r#type: "number", min: "0", value: "{form_value.season}",
                                    placeholder: if matches!(form_value.source.as_str(), "manual" | "batch") { "1" } else { "All seasons" },
                                    oninput: move |e| form.write().season = e.value() } }
                            }
                        }
                        if !form_value.movie {
                            p { class: "hint",
                                if matches!(form_value.source.as_str(), "manual" | "batch") {
                                    "Leave blank to use Season 1 for manual titles or batch numbering."
                                } else {
                                    "Leave blank to include all seasons. Files are matched using their season folder names."
                                }
                            }
                        }
                        if matches!(form_value.source.as_str(),"tvmaze"|"omdb"|"custom"|"tmdb") && (!form_value.movie || form_value.source!="tvmaze") {
                            library_tools::MatchPicker {form,connection,busy,message,onselected:move |title|connection_notice.set(onboarding::Notice::MatchSelected(title))}
                        }
                        if !form_value.movie {
                            if form_value.source == "manual" {
                                label { "Episode titles, one per line" textarea { rows: "6", value: "{form_value.titles}",
                                    oninput: move |e| form.write().titles = e.value() } }
                            }
                            if form_value.source == "batch" {
                                label { "Naming template" input { value: "{form_value.template}",
                                    oninput: move |e| form.write().template = e.value() } }
                                p { class: "hint", "Tokens: {{Series Name}}, {{Season}}, {{Season:02d}}, {{Episode}}, {{Episode:02d}}" }
                            }
                            if form_value.source == "web" {
                                label { "Episode guide URL" input { r#type: "url", value: "{form_value.guide}", placeholder: "https://en.wikipedia.org/…",
                                    oninput: move |e| form.write().guide = e.value() } }
                                p { class: "hint", "Supports season headings with summary cells and simple numbered tables." }
                            }
                        }
                        }
                        div { class: "settings-footer",
                        p {class:"hint",role:"status","{message}"}
                        }
                    }
                }
                div { class: "resize-handle left-resizer", role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-label": "Resize library settings", "aria-controls": "library-settings",
                    "aria-valuemin": "280", "aria-valuemax": "520", "aria-valuenow": "{left_width}",
                    onpointerdown: move |e| { e.prevent_default(); drag.set(Some(PanelDrag { right: false, x: e.client_coordinates().x, width: left_width() })); },
                    ondoubleclick: move |_| left_width.set(340.0),
                    onkeydown: move |e| match e.key() {
                        Key::ArrowLeft => { e.prevent_default(); left_width.set((left_width() - 16.0).max(280.0)); },
                        Key::ArrowRight => { e.prevent_default(); left_width.set((left_width() + 16.0).min(520.0)); },
                        _ => (),
                    }
                }
                if active_panel()=="health" {
                    section {class:"panel health-panel","aria-label":"Library health",
                        if cfg!(any(target_os = "android", target_os = "ios")) {ads::BannerAdSlot {placement:"health"}}
                        div {class:"preview-heading",div {p {class:"eyebrow","YOUR LIBRARY"} h2 {"Library health"}}}
                        library_tools::HealthDashboard {connection,form,plan,busy,consumed,changed:tour().is_some() || changed || refreshing(),refreshing:refreshing()}
                        p {class:"status",role:"status","{message}"}
                    }
                }
                if active_panel()=="settings" {
                    section {class:"panel settings-panel","aria-label":"Settings",
                        div {class:"preview-heading",div {p {class:"eyebrow","PREFERENCES & HISTORY"} h2 {"Settings"}}}
                        library_tools::RenameHistory {connection,form,plan,busy,message,consumed}
                        {updates_panel}
                        DesktopProSettings {}
                        if cfg!(any(target_os = "android", target_os = "ios")) {ads::AdPreferences {}}
                        hr { class:"desktop-pro-divider" }
                        section { class:"settings-group", h2 {"Privacy Policy"}
                            p { class:"hint", "Learn how Media Manager handles your library, connected services, advertising, and privacy choices." }
                            a { href:"https://www.exenreco.com/2026/10/media-manager-privacy-policy", target:"_blank", rel:"noopener noreferrer", "Read Privacy Policy" }
                        }
                        hr { class:"desktop-pro-divider" }
                        section { class:"settings-group", h2 {"Terms & conditions"}
                            p { class:"hint", "Review the terms for using Media Manager, including library operations, third-party services, and purchases." }
                            a { href:"https://www.exenreco.com/2026/12/media-manager-terms-conditions", target:"_blank", rel:"noopener noreferrer", "Read Terms & conditions" }
                        }
                    }
                }
                div { class: "center-column","aria-busy":(busy() || refreshing() || loading_library()).to_string(),
                    if busy() || refreshing() || loading_library() {workspace::PageSpinner {label:if loading_library(){"Loading library files…"}else if refreshing(){"Updating library…"}else{"Working…"}}}
                section { class: "panel preview", id: "rename-preview",
                    if cfg!(any(target_os = "android", target_os = "ios")) {ads::BannerAdSlot {placement:"library"}}
                    div { class: "preview-heading library-heading",
                        div {p {class:"eyebrow","YOUR WORKSPACE"} h2 { "Media library" }}
                        div {class:"library-heading-actions",span {class:"badge","{ready} ready to rename"} workspace::LibraryTabs {active:active_panel}}
                    }
                    div {class:"library-search-tools",
                    div {class:"library-search",workspace::Icon {name:"search"} input {r#type:"search",value:"{search}",placeholder:"Search files…","aria-label":"Search library files",oninput:move|e|search.set(e.value())}}
                        button {class:"library-ordering-button",r#type:"button",title:"Ordering settings","aria-label":"Open ordering settings","aria-haspopup":"dialog","aria-controls":"ordering-dialog",disabled:busy() || confirming() || resume.read().is_some(),onclick:move |_|show_ordering.set(true),workspace::Icon {name:"ordering"}}
                    }

                    if !browsing {p { class: "hint",match preview_request.options.numbering {
                        tv_manager_core::Numbering::Sequence=>"Files are paired in natural filename order. Review carefully if episodes are missing.",
                        tv_manager_core::Numbering::Detected=>"Episode numbers are read from filenames. Custom mappings take precedence. Review every match.",
                        tv_manager_core::Numbering::Absolute=>"Absolute numbers map to the provider's episode order. Confirm anime ordering and specials before applying."
                    }}}
                    p { role: "status", class: "status", "{message}" }
                    if !persistence_error().is_empty() { p { role: "alert", class: "notice", "{persistence_error}" } }
                    if changed { p { class: "notice", "Settings changed. The preview refreshes automatically before applying." } }
                    if conflict { p { class: "notice", "Resolve destination conflicts, then build a new preview." } }
                    if groups.is_empty() {
                        div { class: "empty",workspace::Icon {name:"library"} h3 {if loading_library(){"Loading your files…"}else{"No media files found"}} p {"Choose a folder containing supported media files. Details are optional for browsing your library."} button {class:"primary",onclick:move|_|navigate.call("welcome"),"Check connection"} }
                    } else {
                        for group in &groups {
                        details { class: "season-group", open: true, key: "{group.title(preview_request.movie)}",
                            summary { class: "season-heading",
                                span { "{group.title(preview_request.movie)}" }
                                span { class: "season-count", "{group.file_count()} files · {group.missing.len()} missing" }
                            }
                        div { class: "table-wrap", table {
                            thead { tr { th { "Current file" } th { "Proposed filename" } th { "Status" } th { class: "actions-heading", "Actions" } } }
                            tbody {
                                for (index, row) in group.rows.iter().cloned() {
                                    if search().is_empty() || format!("{} {}",row.source.display(),row.target.display()).to_lowercase().contains(&search().to_lowercase()) {
                                    tr { key: "{index}",class:if selected()==Some(index){"media-row selected"}else{"media-row"},tabindex:if row.directory {"-1"}else{"0"},"aria-selected":(selected()==Some(index)).to_string(),
                                        onclick:move|_|{if !row.directory {selected.set(Some(index));active_panel.set("inspector");}},
                                        onkeydown:move|e|{if !row.directory && (e.key()==Key::Enter || e.key()==Key::Character(" ".into())){e.prevent_default();selected.set(Some(index));active_panel.set("inspector");}},
                                        td { title: "{row.source.display()}", "{row.source.file_name().unwrap_or_default().to_string_lossy()}" }
                                        td { title: "{row.target.display()}", if browsing {"—"} else {"{row.target.file_name().unwrap_or_default().to_string_lossy()}"} }
                                        td { span { class: if matches!(row.status, TaskStatus::Conflict | TaskStatus::Failed) { "error" } else { "" }, if browsing {"Available"}else{"{row.status:?}"} }
                                            if !row.message.is_empty() { small { "{row.message}" } }
                                        }
                                        td { class: "file-actions",
                                            if !row.directory {
                                                button { r#type: "button", class: "row-action", title: "Edit proposed filename", "aria-label": "Edit proposed filename",
                                                    disabled: busy() || browsing || changed || consumed(), onclick: move |e| {e.stop_propagation();selected.set(Some(index));active_panel.set("inspector");},
                                                    svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "1.8",
                                                        path { d: "m16 3 5 5-12 12-6 1 1-6L16 3Z" } path { d: "m13 6 5 5" }
                                                    }
                                                }
                                                button { r#type: "button", class: "row-action", title: "Preview media file", "aria-label": "Preview media file",
                                                    disabled: busy() || changed || !tv_manager_core::rename::is_video(&row.source),
                                                    onclick: move |e| {e.stop_propagation();selected.set(Some(index));active_panel.set("inspector");},
                                                    svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "1.8",
                                                        path { d: "m8 4 12 8-12 8V4Z" }
                                                    }
                                                }
                                            } else { span { class: "hint", "—" } }
                                        }
                                    }
                                }
                                }
                                for episode in &group.missing {
                                    tr { class: "missing-row", key: "missing-{episode.season}-{episode.number}",
                                        td { "Missing file" }
                                        td { "{episode_name(&preview_request, &preview_show, episode).unwrap_or_else(|_| episode.name.clone())}" }
                                        td { "Missing" small { "S{episode.season:02}E{episode.number:02} has no matching file" } }
                                        td { class: "file-actions", span { class: "hint", "—" } }
                                    }
                                }
                            }
                        } }
                        }
                        }
                    }
                    if !posters.is_empty() {
                        details { class: "season-group", open: true,
                            summary { class: "season-heading", "Poster downloads" span { class: "season-count", "{poster_count} ready" } }
                            div { class: "poster-results",
                                for (index, poster) in posters.iter().enumerate() {
                                    div { key: "poster-{index}", class: "poster-result",
                                        strong { "{poster.label}" }
                                        span { class: if poster.status == TaskStatus::Failed { "error" } else { "" }, "{poster.status:?}" }
                                        small { "{poster.target.display()}" }
                                        if !poster.message.is_empty() { small { "{poster.message}" } }
                                    }
                                }
                            }
                        }
                    }
                }
            if plan.read().is_some() && !browsing { footer { class: "apply-bar", role: "toolbar", "aria-label": "Library actions",
                div {
                    strong { "{ready} renames · {poster_count} poster downloads ready" }
                    p { class: "hint", "Review before applying. Rename history keeps original names for Undo." }
                }
                div { class: "apply-actions",
                    button { class: "secondary single-column-only", r#type: "button", "aria-controls": "poster-naming-settings", onclick: move |_| active_panel.set("posters"), "← Back" }
                    button { class: "primary", disabled: !can_apply, onclick: move |_| confirming.set(true),
                        if poster_count > 0 { "Apply renames & posters" } else if ready==1 {"Rename 1 file"} else { "Rename {ready} files" }
                    }
                }
            } }
                }
                div { class: "resize-handle right-resizer", role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-label": "Resize preview sidebar", "aria-controls": "media-inspector-sidebar",
                    "aria-valuemin": "260", "aria-valuemax": "480", "aria-valuenow": "{right_width}",
                    onpointerdown: move |e| { e.prevent_default(); drag.set(Some(PanelDrag { right: true, x: e.client_coordinates().x, width: right_width() })); },
                    ondoubleclick: move |_| right_width.set(300.0),
                    onkeydown: move |e| match e.key() {
                        Key::ArrowLeft => { e.prevent_default(); right_width.set((right_width() + 16.0).min(480.0)); },
                        Key::ArrowRight => { e.prevent_default(); right_width.set((right_width() - 16.0).max(260.0)); },
                        _ => (),
                    }
                }
                workspace::PreviewPanel {onclose:move |_|{show_api.set(false);show_notifications.set(false);selected.set(None);selected_artwork.set(None);if active_panel()=="inspector"{active_panel.set("preview");}},
                    if show_api() {
                        div {class:"utility-sidebar",div {class:"inspector-heading",h2 {"API settings"} button {class:"quiet-icon",r#type:"button","aria-label":"Close API settings",onclick:move |_|workspace::close_preview(),workspace::Icon {name:"close"}}}
                fieldset {disabled:busy() || confirming() || resume.read().is_some(),
                        section { class: "settings-group api-group",
                            if !form_value.movie {
                            menus::ProviderPicker {form}
                            div { class: "provider-settings",
                            h3 { "Provider configuration" }
                            if form_value.source == "tvmaze" { p { class: "hint", "TVMaze is ready to use. No API key required." } }
                            if matches!(form_value.source.as_str(), "manual" | "batch" | "web") { p { class: "hint", "Configure titles, templates or a guide URL in Workspace." } }
                            if form_value.source == "custom" {
                                label { "API base URL" input { value: "{form_value.custom}", placeholder: "https://…",
                                    oninput: move |e| {let mut f=form.write();f.custom=e.value();f.options.selected_id.clear();f.options.poster_override=None;f.options.season_overrides.clear();} } }
                            }
                            if form_value.source == "omdb" || form_value.source == "custom" {
                                label { "API key" input { r#type: "password", value: "{form_value.key}", autocomplete: "off",
                                    oninput: move |e| form.write().key = e.value() } }
                            }
                            }
                        }
                            else {
                                menus::ProviderPicker {form}
                                if form_value.source=="omdb" {label {"OMDb API key" input {r#type:"password",value:"{form_value.key}",oninput:move|e|form.write().key=e.value()}}}
                                if form_value.source=="custom" {
                                    label {"Movie API base URL" input {r#type:"url",value:"{form_value.custom}",placeholder:"https://provider.example/api",oninput:move|e|{let mut f=form.write();f.custom=e.value();f.options.selected_id.clear();f.options.poster_override=None;}}}
                                    label {"Custom API key (optional)" input {r#type:"password",value:"{form_value.key}",autocomplete:"off",oninput:move|e|form.write().key=e.value()}}
                                    p {class:"hint","Supports TMDB-compatible search/movie and movie/{{id}} responses. Image paths may be TMDB paths or full HTTPS poster URLs."}
                                }
                            }
                            if !form_value.movie || matches!(form_value.source.as_str(),"tmdb"|"omdb") {
                            label {if form_value.movie && form_value.source=="tmdb" {"TMDB API key"}else{"TMDB artwork API key (optional)"} input {r#type:"password",value:"{form_value.options.tmdb_key}",autocomplete:"off",oninput:move|e|form.write().options.tmdb_key=e.value()}}
                            p {class:"hint",if form_value.movie && form_value.source=="tmdb" {"Matches movie titles, optional release year, and posters using your TMDB v3 API key."}else{"Adds verified TMDB artwork using the matched IMDb ID. Different season orders require an explicit poster choice."}}
                            }
                        }
                }
                        }
                    } else if show_notifications() {
                        div {class:"utility-sidebar",div {class:"inspector-heading",h2 {"Notifications"} button {class:"quiet-icon",r#type:"button","aria-label":"Close notifications",onclick:move |_|workspace::close_preview(),workspace::Icon {name:"close"}}}
                button {class:"secondary notification-clear",r#type:"button","aria-label":"Clear notifications",title:"Clear notifications",disabled:notification_history.read().is_empty(),onclick:move |_|notification_history.write().clear(),workspace::Icon {name:"trash"} "Clear notifications"}
                if notification_history.read().is_empty() {p {class:"hint","No notifications yet."}}
                notifications::History {history:notification_history}
                        }
                    } else if active_panel()=="posters" {
                        poster::PosterInspector {selection:selected_artwork,inventory:artwork_inventory,plan,connection,busy,onclose:move |_|workspace::close_preview()}
                    } else {
                        workspace::Inspector {selected,plan,connection:snapshot.read().as_ref().map(|(_,c)|c.clone()).unwrap_or_else(||connection_value.clone()),disabled:browsing || changed || consumed() || confirming(),busy,message,onclose:move |_|workspace::close_preview()}
                    }
                }
                section { class: "panel controls artwork-panel", id: "poster-naming-settings", "aria-label": "Artwork settings and preview",
                    div {class:"artwork-content",
                    if cfg!(any(target_os = "android", target_os = "ios")) {ads::BannerAdSlot {placement:"posters"}}
                    div {class:"preview-heading library-heading",
                        div {p {class:"eyebrow","YOUR WORKSPACE"} h2 {"Art work"}}
                        div {class:"library-heading-actions",workspace::LibraryTabs {active:active_panel}
                            button {class:"artwork-download-icon",r#type:"button","aria-label":"Artwork download options",title:"Artwork download options",onclick:move |_|show_downloads.set(true),workspace::Icon {name:"download"}}
                        }
                    }
                    fieldset { disabled: busy() || confirming() || resume.read().is_some(),
                        section { class: "poster-box", "aria-label": "Show and season posters",
                            library_tools::ArtworkPicker {form,connection,plan,inventory:artwork_inventory,selection:selected_artwork,stale:artwork_stale,active:active_panel}
                            if plan.read().is_none() || artwork_stale {
                                p { class: "hint", "Enter a title in Workspace to load its artwork automatically." }
                            } else if artwork.poster.is_none() && artwork.seasons.is_empty() {
                                p { class: "hint", "No posters available from this source." }
                            }
                            if !artwork_stale && !seasons.is_empty() && seasons.iter().any(|season| !artwork.seasons.contains_key(season)) {
                                p { class: "hint", "The selected provider has no poster for some seasons. Those seasons display a placeholder." }
                            }
                            if matches!(preview_request.source, Source::TvMaze) && artwork.poster.is_some() {
                                a { class: "poster-credit", href: "https://www.tvmaze.com", target: "_blank", rel: "noopener noreferrer", "Artwork via TVMaze" }
                            }
                        }
                    }

                    }
                    if downloading_posters(){workspace::PageSpinner {label:"Downloading posters…"}}

                }
            }
            if show_downloads() { menus::SheetDialog {id:"artwork-download-dialog",title:"Download artwork",onclose:move |_|show_downloads.set(false),
                    div {class:"artwork-download-options",
                        div {
                            strong {{format!("{} posters available to download",artwork_inventory.read().iter().filter(|p|p.local_path.is_none() && p.provider.is_some()).count())}}
                            p {class:"hint","Downloads missing show and season posters. Existing images are kept."}
                            p {class:"status",role:"status","{message}"}
                        }
                        div {class:"apply-actions",
                            button {class:"primary",disabled:busy() || refreshing() || changed || consumed() || confirming() || plan.read().is_none() || !artwork_inventory.read().iter().any(|p|p.local_path.is_none() && p.provider.is_some()),onclick:move |_|{
                                let Some(p)=plan() else{return;};let c=connection();
                                busy.set(true);downloading_posters.set(true);message.set("Downloading posters…".into());
                                spawn(async move {
                                    match c.download_artwork(p).await {
                                        Ok(result)=>{
                                            if let Some(current)=selected_artwork() {
                                                if let Some(slot)=result.posters.iter().find(|s|s.id==current.slot.id).cloned(){selected_artwork.set(Some(poster::Selection {slot,url:current.url}));}
                                            }
                                            artwork_inventory.set(result.posters);
                                            message.set(format!("{} posters downloaded; {} existing kept; {} failed.{}",result.downloaded,result.kept,result.failures.len(),result.failures.first().map(|e|format!(" {e}")).unwrap_or_default()));
                                        }
                                        Err(error)=>message.set(format!("Poster downloads failed: {error:#}")),
                                    }
                                    downloading_posters.set(false);busy.set(false);
                                });
                            },if downloading_posters(){"Downloading posters…"}else{"Download all posters"}}
                        }
                    }
            }}
            if show_ordering() {library_tools::OrderingPopup {form,message,disabled:busy() || confirming(),onclose:move |_|show_ordering.set(false)}}
            if drag().is_some() {
                div { class: "resize-capture", onpointerleave: move |_| drag.set(None) }
            }
            if let Some(previous) = pending_resume {
                div { class: "overlay",
                    section { class: "dialog panel resume-dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "resume-title",
                        h2 { id: "resume-title", "Pick up where you left off?" }
                        p { "Restore your previous library, naming options, API settings, poster preferences and panel widths?" }
                        div { class: "resume-summary",
                            strong { if previous.form.name.is_empty() { "Previous workspace" } else { "{previous.form.name}" } }
                            small { if previous.connection.remote { "Remote library: {previous.connection.url}" } else { "Library: {previous.connection.root}" } }
                        }
                        p { class: "hint", "Your connection will be checked before opening the workspace. Workspace refreshes the preview automatically; renames still require confirmation." }
                        if previous.credentials_omitted { p { class: "hint", "API keys and server tokens need to be entered again on this platform." } }
                        div { class: "pair",
                            button { class: "secondary", onclick: move |_| {
                                resume.set(None);
                                persistence_ready.set(true);
                                message.set("Started a new workspace.".into());
                                if session::clear().is_err() { persistence_error.set("Could not discard the saved workspace. New settings will replace it when saved.".into()); }
                            }, "Start fresh" }
                            button { class: "primary", autofocus: true, onclick: move |_| {
                                let f = previous.form.clone();
                                let c = previous.connection.clone();
                                form.set(f.clone()); connection.set(c.clone());
                                left_width.set(previous.left_width); right_width.set(previous.right_width);
                                resume.set(None); persistence_ready.set(true);
                                message.set(if previous.credentials_omitted { "Settings restored. Enter your API key or server token again to rebuild the preview.".into() }
                                    else { "Previous workspace settings restored.".into() });
                                active_panel.set("welcome");
                            }, "Resume workspace" }
                        }
                    }
                }
            }
            if confirming() {
                div { class: "overlay",
                    section { class: "dialog panel", role: "dialog", "aria-modal": "true", "aria-labelledby": "confirm-title",
                        h2 { id: "confirm-title", "Apply this rename plan?" }
                        p { "This will rename {ready} files in the selected library. Files with no episode match will be skipped." }
                        if poster_count > 0 { p { "Also download {poster_count} posters to the library. Existing images will be kept." } }
                        div { class: "pair",
                            button { class: "secondary", onclick: move |_| confirming.set(false), "Keep reviewing" }
                            button { class: "primary", onclick: move |_| {
                                let Some(p) = plan.read().clone() else { return; };
                                let c = connection.read().clone();
                                confirming.set(false); busy.set(true); consumed.set(true); message.set("Applying changes…".into());
                                spawn(async move {
                                    match c.apply(p).await {
                                        Ok(p) => {
                                            let success = p.tasks.iter().filter(|t| t.status == TaskStatus::Applied).count();
                                            let failures = p.tasks.iter().filter(|t| t.status == TaskStatus::Failed).count();
                                            let downloaded = p.posters.iter().filter(|t| t.status == TaskStatus::Applied).count();
                                            let poster_failures = p.posters.iter().filter(|t| t.status == TaskStatus::Failed).count();
                                            notifications::completed(format!("{success} renamed; {failures} rename failures. {downloaded} posters saved; {poster_failures} poster failures."));
                                            message.set(format!("Finished: {success} renamed, {failures} rename failures; {downloaded} posters downloaded, {poster_failures} poster failures. Review results below."));
                                            plan.set(Some(p));
                                            if success > 0 && failures == 0 && poster_failures == 0 { ads::rename_completed(); }
                                        }
                                        Err(e) => message.set(format!("{e:#}. Update the details in Workspace to refresh before retrying.")),
                                    }
                                    busy.set(false);
                                });
                            }, "Apply renames" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod form_tests {
    #[test]
    fn movie_provider_settings_reach_the_shared_request() {
        let mut form = super::Form {
            movie: true,
            source: "tmdb".into(),
            ..Default::default()
        };
        form.options.tmdb_key = "tmdb-test-key".into();
        assert!(
            matches!(form.request().unwrap().source,super::Source::Tmdb {key} if key=="tmdb-test-key")
        );
        form.source = "custom".into();
        form.custom = "https://movies.example/api".into();
        form.key = "custom-key".into();
        let request = form.request().unwrap();
        assert!(request.movie);
        assert!(
            matches!(request.source,super::Source::Custom {base_url,key} if base_url=="https://movies.example/api" && key=="custom-key")
        );
    }
    #[test]
    fn legacy_download_setting_does_not_save_posters_during_renames() {
        let form = super::Form {
            download_posters: true,
            ..Default::default()
        };
        assert!(!form.request().unwrap().download_posters);
    }
    use super::*;

    #[test]
    fn optional_season_selects_all_but_preserves_explicit_seasons_and_specials() {
        let mut form = Form::default();
        assert_eq!(form.request().unwrap().season, None);
        form.season = " 2 ".into();
        assert_eq!(form.request().unwrap().season, Some(2));
        form.season = "0".into();
        assert_eq!(form.request().unwrap().season, Some(0));
        form.season = "-1".into();
        assert!(form.request().is_err());
    }

    #[test]
    fn untagged_manual_sources_default_to_one_and_movies_ignore_the_season() {
        for source in ["manual", "batch"] {
            let mut form = Form {
                source: source.into(),
                ..Default::default()
            };
            assert_eq!(form.request().unwrap().season, Some(1));
            form.movie = true;
            assert_eq!(form.request().unwrap().season, None);
        }
    }
}
