use leptos::*;

#[component]
pub fn ReconnectDriveNotice() -> impl IntoView {
    view! {
        <div class="text-center py-12 px-6 rounded-2xl bg-slate-900/60 border border-amber-800/60 space-y-4">
            <h2 class="text-lg font-bold text-white">
                "Google Drive Connection Expired"
            </h2>
            <p class="text-slate-400 max-w-md mx-auto text-sm">
                "Your Google Drive permission has expired. Reconnect your account to continue accessing your flashcards."
            </p>
            <a
                href="/api/auth/login"
                rel="external"
                class="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl bg-teal-400 hover:bg-teal-300 text-slate-950 font-bold text-sm transition shadow-lg shadow-teal-500/10"
            >
                "Reconnect Google Drive"
            </a>
        </div>
    }
}
