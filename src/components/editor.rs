use leptos::*;
use leptos_router::*;
use wasm_bindgen::JsCast;

use crate::components::ReconnectDriveNotice;
use crate::models::{AuthStatus, Card, CardType};

fn render_markdown(md: &str) -> String {
    let mut options = pulldown_cmark::Options::empty();
    options.insert(pulldown_cmark::Options::ENABLE_TABLES);
    options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(md, options);
    let mut html_output = String::new();
    pulldown_cmark::html::push_html(&mut html_output, parser);
    html_output
}

#[derive(serde::Deserialize)]
struct SaveCardResponse {
    id: String,
}

#[component]
pub fn EditorPage() -> impl IntoView {
    let params = use_params_map();
    let card_id = move || params.with(|p| p.get("id").cloned());
    let query = use_query_map();
    let navigate = use_navigate();

    let (title, set_title) = create_signal(String::new());
    let (text_content, set_text_content) = create_signal(String::new());

    // Selected local hero file & signals
    let (selected_file, set_selected_file) = create_signal(Option::<web_sys::File>::None);
    let (preview_url, set_preview_url) = create_signal(Option::<String>::None);
    let (media_type, set_media_type) = create_signal(Option::<CardType>::None);
    let (existing_hero_url, set_existing_hero_url) = create_signal(Option::<String>::None);
    let (existing_hero_filename, set_existing_hero_filename) = create_signal(Option::<String>::None);
    let (remove_hero, set_remove_hero) = create_signal(false);

    let file_input_ref = create_node_ref::<leptos::html::Input>();

    let (is_saving, set_is_saving) = create_signal(false);
    let (save_message, set_save_message) = create_signal(Option::<String>::None);

    let initial_tab = if query.with_untracked(|q| q.get("tab").map(|t| t == "preview").unwrap_or(false)) {
        "preview"
    } else {
        "edit"
    };
    let (active_tab, set_active_tab) = create_signal(initial_tab);
    let (auth_expired, set_auth_expired) = create_signal(false);

    let _auth_res = create_local_resource(
        || (),
        move |_| async move {
            let resp = gloo_net::http::Request::get("/api/auth/status")
                .send()
                .await
                .ok()?;
            let status = resp.json::<AuthStatus>().await.ok()?;
            if status.auth_expired {
                set_auth_expired.set(true);
            }
            Some(status)
        },
    );

    // Load existing card if editing
    let existing_card = create_local_resource(
        move || card_id(),
        move |id_opt| async move {
            let id = id_opt?;
            let url = format!("/api/cards/{}", id);
            let resp = gloo_net::http::Request::get(&url).send().await.ok()?;
            if resp.status() == 401 {
                set_auth_expired.set(true);
                return None;
            }
            if resp.ok() {
                resp.json::<Card>().await.ok()
            } else {
                None
            }
        },
    );

    create_effect(move |_| {
        if let Some(Some(card)) = existing_card.get() {
            set_title.set(card.title);
            set_text_content.set(card.content);
            set_selected_file.set(None);
            set_preview_url.set(None);
            set_remove_hero.set(false);
            if let Some(input) = file_input_ref.get_untracked() {
                input.set_value("");
            }

            if let Some(hero) = card.hero {
                set_media_type.set(Some(hero.media_type));
                set_existing_hero_url.set(Some(hero.url));
                set_existing_hero_filename.set(Some(hero.filename));
            } else {
                set_media_type.set(None);
                set_existing_hero_url.set(None);
                set_existing_hero_filename.set(None);
            }
        }
    });

    let on_file_change = move |ev: leptos::ev::Event| {
        let target = ev.target();
        if let Some(target) = target {
            if let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() {
                if let Some(files) = input.files() {
                    if let Some(file) = files.get(0) {
                        let fname = file.name();
                        let ext = fname.rsplit('.').next().unwrap_or("").to_lowercase();
                        let ctype = CardType::media_from_extension(&ext);
                        if ctype.is_none() {
                            set_save_message.set(Some(format!("Unsupported media format: .{}", ext)));
                            return;
                        }

                        set_media_type.set(ctype);
                        set_remove_hero.set(false);

                        // Auto-fill title if empty
                        if title.get().trim().is_empty() {
                            let name_part = fname.rsplit_once('.').map(|(n, _)| n).unwrap_or(&fname);
                            set_title.set(name_part.to_string());
                        }

                        if let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) {
                            set_preview_url.set(Some(url));
                        }
                        set_selected_file.set(Some(file));
                    }
                }
            }
        }
    };

    let on_remove_hero = move |_| {
        set_selected_file.set(None);
        set_preview_url.set(None);
        set_media_type.set(None);
        set_existing_hero_url.set(None);
        set_existing_hero_filename.set(None);
        set_remove_hero.set(true);

        if let Some(input) = file_input_ref.get() {
            input.set_value("");
        }
    };

    let active_hero_url = move || {
        if remove_hero.get() {
            None
        } else {
            preview_url.get().or_else(|| existing_hero_url.get())
        }
    };

    let on_delete = move |_| {
        if let Some(id) = card_id() {
            spawn_local(async move {
                let url = format!("/api/cards/{}", id);
                if let Ok(resp) = gloo_net::http::Request::delete(&url).send().await {
                    if resp.status() == 401 {
                        set_auth_expired.set(true);
                        return;
                    }
                }
                if let Some(window) = web_sys::window() {
                    let _ = window.location().set_href("/");
                }
            });
        }
    };

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_is_saving.set(true);
        set_save_message.set(None);

        let t = title.get().trim().to_string();
        let content_val = text_content.get();
        let has_hero = active_hero_url().is_some();

        if content_val.trim().is_empty() && !has_hero {
            set_is_saving.set(false);
            set_save_message.set(Some("Please add markdown note text or attach hero media.".to_string()));
            return;
        }

        let cid = card_id();
        let form_data = match web_sys::FormData::new() {
            Ok(fd) => fd,
            Err(_) => {
                set_is_saving.set(false);
                set_save_message.set(Some("Could not initialize form data.".to_string()));
                return;
            }
        };

        let _ = form_data.append_with_str("title", &t);
        let _ = form_data.append_with_str("content", &content_val);
        let _ = form_data.append_with_str("remove_hero", if remove_hero.get() { "true" } else { "false" });
        if let Some(id) = cid {
            let _ = form_data.append_with_str("folder_id", &id);
        }
        if let Some(file) = selected_file.get() {
            let _ = form_data.append_with_blob_and_filename("hero", &file, &file.name());
        }

        let navigate = navigate.clone();
        spawn_local(async move {
            let resp = gloo_net::http::Request::post("/api/cards/save")
                .body(form_data);

            match resp {
                Ok(r) => match r.send().await {
                    Ok(resp) if resp.ok() => {
                        set_is_saving.set(false);
                        set_save_message.set(Some("Saved successfully to Google Drive!".to_string()));
                        if let Ok(data) = resp.json::<SaveCardResponse>().await {
                            set_active_tab.set("preview");
                            if let Some(cid_val) = card_id() {
                                if cid_val == data.id {
                                    existing_card.refetch();
                                }
                            }
                            navigate(&format!("/editor/{}?tab=preview", data.id), Default::default());
                        }
                    }
                    Ok(resp) if resp.status() == 401 => {
                        set_is_saving.set(false);
                        set_auth_expired.set(true);
                    }
                    Ok(resp) => {
                        set_is_saving.set(false);
                        let err_text = resp.text().await.unwrap_or_else(|_| "Failed to save card".to_string());
                        set_save_message.set(Some(err_text));
                    }
                    Err(_) => {
                        set_is_saving.set(false);
                        set_save_message.set(Some("Error sending request.".to_string()));
                    }
                },
                Err(_) => {
                    set_is_saving.set(false);
                    set_save_message.set(Some("Error initiating request.".to_string()));
                }
            }
        });
    };

    view! {
        <div class="max-w-3xl mx-auto space-y-6 pb-12">
            <div class="flex items-center justify-between pb-4 border-b border-slate-800">
                <div>
                    <h1 class="text-2xl font-bold text-white tracking-tight">
                        {move || if card_id().is_some() { "Edit Flashcard" } else { "Create Flashcard" }}
                    </h1>
                    <p class="text-xs text-slate-400 mt-1">
                        "Single-sided flashcard stored in Google Drive as "
                        <code class="font-mono text-teal-400">"<card-name>/index.md"</code>
                        " + optional "
                        <code class="font-mono text-teal-400">"hero.<ext>"</code>
                    </p>
                </div>
                <div class="flex items-center gap-1 bg-slate-900 p-1 rounded-lg border border-slate-800">
                    <button
                        type="button"
                        on:click=move |_| set_active_tab.set("edit")
                        class=move || {
                            if active_tab.get() == "edit" {
                                "px-3 py-1.5 text-xs font-semibold rounded-md bg-teal-400 text-slate-950 transition"
                            } else {
                                "px-3 py-1.5 text-xs font-semibold rounded-md text-slate-300 hover:bg-slate-800 transition"
                            }
                        }
                    >
                        "Edit"
                    </button>
                    <button
                        type="button"
                        on:click=move |_| set_active_tab.set("preview")
                        class=move || {
                            if active_tab.get() == "preview" {
                                "px-3 py-1.5 text-xs font-semibold rounded-md bg-teal-400 text-slate-950 transition"
                            } else {
                                "px-3 py-1.5 text-xs font-semibold rounded-md text-slate-300 hover:bg-slate-800 transition"
                            }
                        }
                    >
                        "Preview"
                    </button>
                </div>
            </div>

            {move || if auth_expired.get() {
                view! { <ReconnectDriveNotice /> }.into_view()
            } else {
                view! { <></> }.into_view()
            }}

            {move || save_message.get().map(|msg| {
                let is_ok = msg.contains("success") || msg.contains("Saved");
                let color_class = if is_ok {
                    "bg-emerald-950/60 border-emerald-800/80 text-emerald-300"
                } else {
                    "bg-rose-950/60 border-rose-800/80 text-rose-300"
                };
                view! {
                    <div class=format!("p-3 rounded-lg border text-xs {}", color_class)>
                        {msg}
                    </div>
                }
            })}

            {move || {
                if card_id().is_some() && existing_card.loading().get() {
                    view! {
                        <div class="py-16 flex flex-col items-center justify-center gap-3 text-slate-400">
                            <div class="w-6 h-6 border-2 border-teal-400 border-t-transparent rounded-full animate-spin"></div>
                            <span class="text-xs">"Loading card..."</span>
                        </div>
                    }.into_view()
                } else {
                    view! { <></> }.into_view()
                }
            }}

            <form
                on:submit=on_submit
                class=move || {
                    if card_id().is_some() && existing_card.loading().get() {
                        "hidden"
                    } else {
                        "space-y-6"
                    }
                }
            >
                <fieldset disabled=move || is_saving.get() class="space-y-6 disabled:opacity-60">

                // Edit Tab
                <div class=move || if active_tab.get() == "edit" { "space-y-6" } else { "hidden" }>
                    // Card Title
                    <div>
                        <label class="block text-xs font-semibold text-slate-300 mb-1">
                            "Card Title (Folder Name)"
                        </label>
                        <input
                            type="text"
                            required
                            placeholder="e.g. guitar-c-major-scale"
                            prop:value=move || title.get()
                            on:input=move |ev| set_title.set(event_target_value(&ev))
                            class="w-full px-3.5 py-2 rounded-lg bg-slate-900 border border-slate-800 focus:border-teal-500 text-white text-sm outline-none transition font-mono"
                        />
                    </div>

                    // Hero Media (Optional)
                    <div class="space-y-3 p-4 rounded-xl bg-slate-900/40 border border-slate-800">
                        <div class="flex items-center justify-between">
                            <label class="block text-xs font-semibold text-slate-300">
                                "Hero Media (Optional — Audio, Video, or Image)"
                            </label>
                            {move || if active_hero_url().is_some() {
                                view! {
                                    <button
                                        type="button"
                                        on:click=on_remove_hero
                                        class="text-rose-400 hover:text-rose-300 text-xs font-semibold transition"
                                    >
                                        "Remove Hero"
                                    </button>
                                }.into_view()
                            } else {
                                view! { <></> }.into_view()
                            }}
                        </div>

                        <input
                            type="file"
                            accept="audio/*,video/*,image/*"
                            node_ref=file_input_ref
                            on:change=on_file_change
                            class="block w-full text-xs text-slate-400 file:mr-4 file:py-2 file:px-3 file:rounded-lg file:border-0 file:text-xs file:font-semibold file:bg-teal-400 file:text-slate-950 hover:file:bg-teal-300 file:cursor-pointer cursor-pointer bg-slate-900 border border-slate-800 rounded-lg p-1.5"
                        />

                        {move || {
                            if let Some(src) = active_hero_url() {
                                let source_label = if selected_file.get().is_some() {
                                    "Local File".to_string()
                                } else {
                                    existing_hero_filename.get().unwrap_or_else(|| "Current Drive Hero".to_string())
                                };
                                let ctype = media_type.get().unwrap_or(CardType::Audio);

                                view! {
                                    <div class="mt-3 p-3 rounded-lg bg-slate-950/80 border border-slate-800 space-y-2">
                                        <div class="flex items-center justify-between text-[11px] text-slate-400">
                                            <span class="text-teal-300 font-medium">"Attached Hero"</span>
                                            <span class="font-mono">{source_label}</span>
                                        </div>
                                        <div class="flex justify-center items-center py-2">
                                            {match ctype {
                                                CardType::Audio => view! {
                                                    <audio controls=true class="w-full max-w-md" src=src />
                                                }.into_view(),
                                                CardType::Video => view! {
                                                    <video controls=true class="max-h-[40vh] w-full rounded" src=src />
                                                }.into_view(),
                                                CardType::Image => view! {
                                                    <img class="max-h-[40vh] rounded object-contain mx-auto" src=src alt="Hero Preview" />
                                                }.into_view(),
                                                CardType::Text => view! { <></> }.into_view(),
                                            }}
                                        </div>
                                    </div>
                                }.into_view()
                            } else {
                                view! { <></> }.into_view()
                            }
                        }}
                    </div>

                    // Note Content (Markdown)
                    <div>
                        <div class="flex items-center justify-between mb-1">
                            <label class="block text-xs font-semibold text-slate-300">
                                "Note Content (Markdown — index.md)"
                            </label>
                            <span class="text-[11px] text-slate-500">"Optional when hero media is attached"</span>
                        </div>
                        <textarea
                            rows="10"
                            placeholder="Write your markdown note here..."
                            prop:value=move || text_content.get()
                            on:input=move |ev| set_text_content.set(event_target_value(&ev))
                            class="w-full p-3.5 rounded-lg bg-slate-900 border border-slate-800 focus:border-teal-500 text-white text-sm outline-none transition font-mono resize-y"
                        />
                    </div>
                </div>

                // Preview Tab
                <div class=move || if active_tab.get() == "preview" { "space-y-6" } else { "hidden" }>
                    <div class="p-6 rounded-2xl bg-slate-900/80 border border-slate-800 space-y-6 shadow-xl">
                        <div class="flex items-center justify-between border-b border-slate-800 pb-3">
                            <h2 class="text-lg font-bold text-white">{move || title.get()}</h2>
                            <span class="text-xs font-mono px-2.5 py-1 rounded-full bg-teal-500/10 text-teal-400 border border-teal-500/20">
                                {move || {
                                    if let Some(ctype) = media_type.get() {
                                        format!("{} {}", ctype.icon(), ctype.label())
                                    } else {
                                        "📝 Text Note".to_string()
                                    }
                                }}
                            </span>
                        </div>

                        // Hero Media in Preview
                        {move || {
                            if let Some(src) = active_hero_url() {
                                let ctype = media_type.get().unwrap_or(CardType::Audio);
                                match ctype {
                                    CardType::Audio => view! {
                                        <div class="flex flex-col items-center justify-center p-6 bg-slate-950/60 rounded-xl border border-slate-800 space-y-3">
                                            <div class="text-3xl">"🎵"</div>
                                            <audio controls=true class="w-full max-w-md" src=src />
                                        </div>
                                    }.into_view(),
                                    CardType::Video => view! {
                                        <div class="flex justify-center bg-black rounded-xl overflow-hidden border border-slate-800">
                                            <video controls=true class="w-full max-h-[60vh]" src=src />
                                        </div>
                                    }.into_view(),
                                    CardType::Image => view! {
                                        <div class="flex justify-center py-2 bg-slate-950/40 rounded-xl border border-slate-800/60">
                                            <img src=src alt="Hero" class="max-w-full max-h-[60vh] rounded-lg object-contain" />
                                        </div>
                                    }.into_view(),
                                    CardType::Text => view! { <></> }.into_view(),
                                }
                            } else {
                                view! { <></> }.into_view()
                            }
                        }}

                        // Markdown Note in Preview
                        {move || {
                            let content = text_content.get();
                            if !content.trim().is_empty() {
                                let html = render_markdown(&content);
                                view! {
                                    <div class="prose prose-invert max-w-none text-slate-100 text-base leading-relaxed" inner_html=html />
                                }.into_view()
                            } else if active_hero_url().is_none() {
                                view! {
                                    <div class="text-center py-12 text-slate-500 text-xs font-mono">
                                        "Empty card — add hero media or markdown note in Edit tab."
                                    </div>
                                }.into_view()
                            } else {
                                view! { <></> }.into_view()
                            }
                        }}
                    </div>
                </div>

                <div class="flex items-center justify-between pt-4 border-t border-slate-800">
                    <div>
                        {move || if card_id().is_some() {
                            view! {
                                <button
                                    type="button"
                                    on:click=on_delete
                                    class="px-4 py-2 text-xs font-semibold text-rose-400 hover:text-rose-300 transition"
                                >
                                    "Delete Card"
                                </button>
                            }.into_view()
                        } else {
                            view! { <div /> }.into_view()
                        }}
                    </div>
                    <div class="flex items-center gap-3">
                        <A
                            href="/"
                            class="px-4 py-2 text-xs font-medium text-slate-400 hover:text-white transition"
                        >
                            "Cancel"
                        </A>
                        <button
                            type="submit"
                            disabled=move || is_saving.get()
                            class="px-6 py-2.5 text-xs font-bold rounded-lg bg-teal-400 hover:bg-teal-300 disabled:opacity-50 text-slate-950 transition shadow-md shadow-teal-500/10"
                        >
                            {move || if is_saving.get() { "Saving..." } else { "Save Card to Drive" }}
                        </button>
                    </div>
                </div>
                </fieldset>
            </form>
        </div>
    }
}
