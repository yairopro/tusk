use leptos::*;
use leptos_meta::*;
use leptos_router::*;

use crate::components::editor::*;
use crate::components::home::*;
use crate::components::nav::*;
use crate::components::study::*;
use crate::models::AuthStatus;

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    let auth_status = create_local_resource(
        || (),
        |_| async move {
            gloo_net::http::Request::get("/api/auth/status")
                .send()
                .await
                .ok()?
                .json::<AuthStatus>()
                .await
                .ok()
        },
    );
    let mobile_open = create_rw_signal(false);

    create_effect(move |_| {
        #[cfg(feature = "hydrate")]
        {
            let _ = js_sys::eval(
                "if ('serviceWorker' in navigator) { navigator.serviceWorker.register('/sw.js'); }",
            );
        }
    });

    view! {
        <Stylesheet id="leptos" href="/pkg/tusk.css"/>
        <Link rel="icon" href="/favicon.ico"/>
        <Link rel="manifest" href="/manifest.json"/>
        <Link rel="apple-touch-icon" href="/icons/apple-touch-icon.png"/>
        <Title text="Tusk"/>
        <Meta name="viewport" content="width=device-width, initial-scale=1.0"/>
        <Meta name="theme-color" content="#020617"/>
        <Meta name="apple-mobile-web-app-capable" content="yes"/>

        <Router>
            <Nav auth_status=auth_status mobile_open=mobile_open/>
            <div class="flex min-h-[calc(100vh-4rem)]">
                <Sidebar auth_status=auth_status mobile_open=mobile_open/>
                <main class="flex-1 min-w-0 max-w-5xl mx-auto px-4 py-8">
                    <Routes>
                        <Route path="/" view=StudyPage/>
                        <Route path="/browse" view=HomePage/>
                        <Route path="/study" view=StudyPage/>
                        <Route path="/editor" view=EditorPage/>
                        <Route path="/editor/:id" view=EditorPage/>
                    </Routes>
                </main>
            </div>
        </Router>
    }
}
