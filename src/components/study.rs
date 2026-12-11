use leptos::*;
use rand::seq::SliceRandom;

use crate::components::ReconnectDriveNotice;
use crate::models::{AuthStatus, Card, CardSummary, CardType};

fn render_markdown(md: &str) -> String {
    let mut options = pulldown_cmark::Options::empty();
    options.insert(pulldown_cmark::Options::ENABLE_TABLES);
    options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(md, options);
    let mut html_output = String::new();
    pulldown_cmark::html::push_html(&mut html_output, parser);
    html_output
}

#[component]
pub fn StudyPage() -> impl IntoView {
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

    let card_summaries = create_local_resource(
        || (),
        move |_| async move {
            let resp = gloo_net::http::Request::get("/api/cards").send().await.ok()?;
            if resp.status() == 401 {
                set_auth_expired.set(true);
                return None;
            }
            if resp.ok() {
                resp.json::<Vec<CardSummary>>().await.ok()
            } else {
                None
            }
        },
    );

    let (current_card_id, set_current_card_id) = create_signal(Option::<String>::None);

    create_effect(move |_| {
        if let Some(Some(summaries)) = card_summaries.get() {
            if !summaries.is_empty() && current_card_id.get().is_none() {
                let mut rng = rand::thread_rng();
                if let Some(picked) = summaries.choose(&mut rng) {
                    set_current_card_id.set(Some(picked.id.clone()));
                }
            }
        }
    });

    let pick_next_card = move || {
        if let Some(Some(summaries)) = card_summaries.get() {
            if summaries.is_empty() {
                return;
            }
            let mut rng = rand::thread_rng();
            let current_id = current_card_id.get();
            // Try to pick a different card if possible
            let mut candidates: Vec<&CardSummary> = summaries
                .iter()
                .filter(|s| Some(s.id.clone()) != current_id)
                .collect();
            if candidates.is_empty() {
                candidates = summaries.iter().collect();
            }
            if let Some(picked) = candidates.choose(&mut rng) {
                set_current_card_id.set(Some(picked.id.clone()));
            }
        }
    };

    let active_card = create_local_resource(
        move || current_card_id.get(),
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

    view! {
        <div class="max-w-3xl mx-auto space-y-6">
            <div class="flex items-center justify-between">
                <div>
                    <h1 class="text-xl font-bold text-white tracking-tight">"Recall Session"</h1>
                    <p class="text-xs text-slate-400">"Single-sided review from your Google Drive deck"</p>
                </div>
            </div>

            {move || {
                if auth_expired.get() {
                    view! { <ReconnectDriveNotice /> }.into_view()
                } else {
                    view! {
                        <Suspense fallback=move || view! { <div class="text-slate-500 text-center py-24">"Drawing a card..."</div> }>
                            {move || {
                                match card_summaries.get() {
                                    None => return view! {
                                        <div class="text-center py-24 text-slate-500 text-sm">"Drawing random card..."</div>
                                    }.into_view(),
                                    Some(None) => return view! {
                                        <div class="text-center py-24 rounded-2xl bg-slate-900/40 border border-slate-800">
                                            <p class="text-slate-400 text-sm mb-4">"No cards found to study. Pick a folder or create new cards."</p>
                                            <a href="/" class="text-xs text-teal-400 font-semibold underline">"Return to Dashboard"</a>
                                        </div>
                                    }.into_view(),
                                    Some(Some(ref summaries)) if summaries.is_empty() => return view! {
                                        <div class="text-center py-24 rounded-2xl bg-slate-900/40 border border-slate-800">
                                            <p class="text-slate-400 text-sm mb-4">"No cards found to study. Pick a folder or create new cards."</p>
                                            <a href="/" class="text-xs text-teal-400 font-semibold underline">"Return to Dashboard"</a>
                                        </div>
                                    }.into_view(),
                                    _ => {}
                                }

                                match active_card.get() {
                                    Some(Some(card)) => {
                                        let icon = card.card_type.icon();
                                        let label = card.card_type.label();
                                        let title = card.title.clone();
                                        let hero = card.hero.clone();
                                        let content = card.content.clone();

                                        view! {
                                            <div class="space-y-6">
                                                <div class="p-6 md:p-8 rounded-2xl bg-slate-900 border border-slate-800 shadow-2xl space-y-6">
                                                    <div class="flex items-center justify-between pb-4 border-b border-slate-800">
                                                        <div class="flex items-center gap-2">
                                                            <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-slate-800 text-xs font-medium text-slate-300">
                                                                <span>{icon}</span>
                                                                <span>{label}</span>
                                                            </span>
                                                            <h2 class="text-lg font-bold text-white">{title.clone()}</h2>
                                                        </div>
                                                    </div>

                                                    <div class="py-2 space-y-6">
                                                        // Hero media if present
                                                        {if let Some(h) = hero {
                                                            match h.media_type {
                                                                CardType::Audio => view! {
                                                                    <div class="flex flex-col items-center justify-center p-6 bg-slate-950/60 rounded-xl border border-slate-800 space-y-3">
                                                                        <div class="text-3xl">"🎵"</div>
                                                                        <audio controls=true class="w-full max-w-md" src=h.url />
                                                                    </div>
                                                                }.into_view(),
                                                                CardType::Video => view! {
                                                                    <div class="flex justify-center bg-black rounded-xl overflow-hidden border border-slate-800">
                                                                        <video controls=true class="w-full max-h-[60vh]" src=h.url />
                                                                    </div>
                                                                }.into_view(),
                                                                CardType::Image => view! {
                                                                    <div class="flex justify-center py-2 bg-slate-950/40 rounded-xl border border-slate-800/60">
                                                                        <img src=h.url alt=title.clone() class="max-w-full max-h-[60vh] rounded-lg object-contain" />
                                                                    </div>
                                                                }.into_view(),
                                                                CardType::Text => view! { <></> }.into_view(),
                                                            }
                                                        } else {
                                                            view! { <></> }.into_view()
                                                        }}

                                                        // Markdown content below hero
                                                        {if !content.trim().is_empty() {
                                                            let html = render_markdown(&content);
                                                            view! {
                                                                <div class="prose prose-invert max-w-none text-slate-100 text-base leading-relaxed" inner_html=html />
                                                            }.into_view()
                                                        } else {
                                                            view! { <></> }.into_view()
                                                        }}
                                                    </div>
                                                </div>

                                                <div class="flex items-center justify-center pt-2">
                                                    <button
                                                        on:click=move |_| pick_next_card()
                                                        class="px-8 py-3.5 text-sm font-bold rounded-xl bg-teal-400 hover:bg-teal-300 text-slate-950 transition shadow-md shadow-teal-500/10"
                                                    >
                                                        "Next Random Card →"
                                                    </button>
                                                </div>
                                            </div>
                                        }.into_view()
                                    }
                                    Some(None) if current_card_id.get().is_none() => view! {
                                        <div class="text-center py-24 text-slate-500 text-sm">"Drawing random card..."</div>
                                    }.into_view(),
                                    Some(None) => view! {
                                        <div class="text-center py-24 rounded-2xl bg-slate-900/40 border border-slate-800">
                                            <p class="text-slate-400 text-sm mb-4">"No cards found to study. Pick a folder or create new cards."</p>
                                            <a href="/" class="text-xs text-teal-400 font-semibold underline">"Return to Dashboard"</a>
                                        </div>
                                    }.into_view(),
                                    None => view! {
                                        <div class="text-center py-24 text-slate-500 text-sm">"Drawing random card..."</div>
                                    }.into_view(),
                                }
                            }}
                        </Suspense>
                    }.into_view()
                }
            }}
        </div>
    }
}
