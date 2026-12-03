use leptos::*;
use leptos_meta::*;
use leptos_router::*;

use crate::components::editor::*;
use crate::components::home::*;
use crate::components::nav::*;
use crate::components::study::*;

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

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
            <Nav/>
            <main class="max-w-5xl mx-auto px-4 py-8">
                <Routes>
                    <Route path="/" view=StudyPage/>
                    <Route path="/study" view=StudyPage/>
                    <Route path="/editor" view=EditorPage/>
                    <Route path="/editor/:id" view=EditorPage/>
                </Routes>
            </main>
        </Router>
    }
}
