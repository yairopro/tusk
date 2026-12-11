use leptos::*;
use leptos_router::*;

use crate::components::folder_picker::FolderPicker;
use crate::models::AuthStatus;

#[component]
pub fn Nav(
    auth_status: Resource<(), Option<AuthStatus>>,
    mobile_open: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <header class="border-b border-slate-800 bg-slate-900/70 backdrop-blur sticky top-0 z-50">
            <div class="px-4 h-16 flex items-center justify-between">
                <div class="flex items-center gap-3">
                    <button
                        type="button"
                        on:click=move |_| mobile_open.update(|v| *v = !*v)
                        class="md:hidden p-2 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition"
                        aria-label="Toggle navigation"
                    >
                        <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 12h16M4 18h16"/>
                        </svg>
                    </button>
                    <A href="/" class="flex items-center gap-2.5 text-xl font-bold tracking-tight text-white hover:text-teal-400 transition">
                        <span>"Tusk"</span>
                    </A>
                </div>

                <div class="flex items-center gap-3">
                    <A
                        href="/editor"
                        class="hidden sm:inline-flex items-center px-3 py-1.5 rounded-lg text-sm font-medium text-slate-300 hover:bg-slate-800 hover:text-white transition"
                    >
                        "+ New Card"
                    </A>
                    <Suspense fallback=move || view! { <span class="text-xs text-slate-500">"Loading..."</span> }>
                        {move || {
                            auth_status.get().map(|status_opt| {
                                match status_opt {
                                    Some(status) if status.is_authenticated => {
                                        ().into_view()
                                    }
                                    Some(status) if status.auth_expired => {
                                        view! {
                                            <a
                                                href="/api/auth/login"
                                                rel="external"
                                                class="flex items-center gap-2 px-4 py-2 text-sm font-semibold text-slate-950 bg-teal-400 hover:bg-teal-300 rounded-lg shadow-sm transition"
                                            >
                                                <span>"Reconnect Google"</span>
                                            </a>
                                        }.into_view()
                                    }
                                    _ => {
                                        view! {
                                            <a
                                                href="/api/auth/login"
                                                rel="external"
                                                class="flex items-center gap-2 px-4 py-2 text-sm font-semibold text-slate-950 bg-teal-400 hover:bg-teal-300 rounded-lg shadow-sm transition"
                                            >
                                                <span>"Sign in with Google"</span>
                                            </a>
                                        }.into_view()
                                    }
                                }
                            })
                        }}
                    </Suspense>
                </div>
            </div>
        </header>
    }
}

#[component]
pub fn Sidebar(
    auth_status: Resource<(), Option<AuthStatus>>,
    mobile_open: RwSignal<bool>,
) -> impl IntoView {
    let close_mobile = move |_| mobile_open.set(false);

    view! {
        // Mobile backdrop
        <Show when=move || mobile_open.get()>
            <div
                on:click=close_mobile
                class="fixed inset-0 top-16 bg-slate-950/60 backdrop-blur-sm z-30 md:hidden"
            />
        </Show>

        <aside class=move || {
            let base = "fixed md:sticky top-16 left-0 z-40 h-[calc(100vh-4rem)] w-56 shrink-0 border-r border-slate-800 bg-slate-900/95 md:bg-slate-900/40 backdrop-blur flex flex-col p-4 transition-transform duration-200 md:translate-x-0";
            if mobile_open.get() {
                format!("{base} translate-x-0")
            } else {
                format!("{base} -translate-x-full")
            }
        }>
            <nav class="flex flex-col flex-1 gap-1 text-sm font-medium text-slate-300">
                <A
                    href="/browse"
                    on:click=close_mobile
                    class="flex items-center gap-3 px-3 py-2.5 rounded-lg hover:bg-slate-800 hover:text-white transition aria-[current=page]:bg-slate-800 aria-[current=page]:text-teal-400"
                >
                    <span>"Browse"</span>
                </A>
                <A
                    href="/study"
                    on:click=close_mobile
                    class="flex items-center gap-3 px-3 py-2.5 rounded-lg hover:bg-slate-800 hover:text-white transition aria-[current=page]:bg-slate-800 aria-[current=page]:text-teal-400"
                >
                    <span>"Study"</span>
                </A>

                <Suspense fallback=|| ()>
                    {move || {
                        auth_status.get().flatten().and_then(|status| {
                            status.is_authenticated.then(|| {
                                view! {
                                    <div class="mt-auto pt-4 border-t border-slate-800 space-y-1">
                                        <crate::migrate::MigrateButton />
                                        <FolderPicker
                                            api_key=status.google_api_key.clone()
                                            client_id=status.google_client_id.clone()
                                            current_folder_name=status.selected_folder_name.clone()
                                            on_folder_selected=Callback::new(move |_| {
                                                auth_status.refetch();
                                            })
                                            on_open=Callback::new(move |_| mobile_open.set(false))
                                        />
                                        <a
                                            href="/api/auth/logout"
                                            rel="external"
                                            class="flex items-center gap-3 px-3 py-2.5 rounded-lg text-slate-400 hover:bg-slate-800 hover:text-rose-400 transition"
                                        >
                                            <span>"Disconnect"</span>
                                        </a>
                                    </div>
                                }
                            })
                        })
                    }}
                </Suspense>
            </nav>
        </aside>
    }
}
