# Session 1, subagent 4: web-fetch: Research axum 0.8 extractors and maud

### User

Answer precisely, quoting official sources:
1. From docs.rs for axum 0.8 (https://docs.rs/axum/0.8/axum/extract/index.html, section "Customizing extractor responses", and https://docs.rs/axum/0.8/axum/extract/derive.FromRequest.html): the exact pattern to wrap `Json` so its rejection becomes a custom error type, i.e. `#[derive(FromRequest)] #[from_request(via(axum::Json), rejection(ApiError))] struct AppJson<T>(T);` Which cargo feature enables the derive ("macros")? What status code does axum's default `Json` rejection return for a body that is valid JSON but fails to deserialize (e.g. an unknown enum variant) vs malformed JSON? Quote.
2. From https://docs.rs/axum-extra/latest/axum_extra/extract/struct.Form.html : how axum_extra's Form differs from axum's Form for repeated keys (e.g. `skill=a&skill=b` into `Vec<String>`), which feature flag enables it, and which axum-extra version pairs with axum 0.8.
3. From the maud book https://maud.lambda.xyz/web-frameworks.html (and docs.rs/maud): maud's axum integration: the feature name, which axum version the latest maud supports (axum 0.8?), and how `Markup` is returned from an axum handler. Also confirm maud escapes interpolated strings by default.
4. From https://github.com/askama-rs/askama (README or book https://askama.readthedocs.io) briefly: how askama 0.14+ integrates with axum (askama_web crate?), to compare with maud.
Quote the relevant lines and give URLs.

**Tool call: `WebFetch`**

```
{
  "url": "https://docs.rs/axum/0.8/axum/extract/index.html",
  "prompt": "Find the section \"Customizing extractor responses\". Quote verbatim the example showing the AppJson wrapper with #[derive(FromRequest)] and #[from_request(via(axum::Json), rejection(ApiError))], and quote any text stating which cargo feature enables the derive macro. Also quote any text describing the status code and rejection behavior of Json for malformed JSON versus valid JSON with wrong data types (e.g. unknown enum variant). Include the exact status codes if stated."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://docs.rs/axum/0.8/axum/extract/derive.FromRequest.html",
  "prompt": "Quote verbatim the text about which cargo feature enables this derive macro (e.g. \"macros\" feature), and the example using #[from_request(via(...), rejection(...))]. Quote any text about the rejection type requirements."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://docs.rs/axum-extra/latest/axum_extra/extract/struct.Form.html",
  "prompt": "Quote verbatim the description of how this Form differs from axum's Form regarding repeated keys (e.g. skill=a&skill=b into Vec<String>). Quote the feature flag required to enable it (e.g. \"form\" feature) and any text stating the axum version it pairs with, and the axum-extra version shown."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://maud.lambda.xyz/web-frameworks.html",
  "prompt": "Quote verbatim the section on axum integration: the cargo feature name, the axum version used, and the example showing how Markup is returned from a handler (including any IntoResponse notes). Quote exact lines."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://github.com/askama-rs/askama",
  "prompt": "Find how askama integrates with axum in version 0.14 or later: the crate name (e.g. askama_web or askama_axum), feature flags, and any quoted README lines about axum integration. Quote the exact relevant lines briefly."
}
```

**Result:**

```
Fetched https://maud.lambda.xyz/web-frameworks.html from a non-preapproved source (HTTP 200 OK, text/html, 6978 characters).
<fetched-web-content>
Web framework integration - Maud, a macro for writing HTML

[maud](.)
=========

*   [Getting started](getting-started.html)
*   [Text and escaping](text-escaping.html)
*   [Elements and attributes](elements-attributes.html)
*   [Splices and toggles](splices-toggles.html)
*   [Control structures](control-structures.html)
*   [Partials](partials.html)
*   [The `Render` trait](render-trait.html)
*   **Web framework integration**
*   [Frequently asked questions](faq.html)

*   [API documentation](https://docs.rs/maud/)
*   [GitHub](https://github.com/lambda-fairy/maud)

Web framework integration
-------------------------

Maud includes support for these web frameworks: [Actix](https://actix.rs/), [Rocket](https://rocket.rs/), [Rouille](https://github.com/tomaka/rouille), [Tide](https://docs.rs/tide/), [Axum](https://docs.rs/axum/) and [Poem](https://github.com/poem-web/poem).

[](#actix)Actix
---------------

Actix support is available with the "actix-web" feature:

    # ...
    [dependencies]
    maud = { version = "*", features = ["actix-web"] }
    # ...
    

Actix request handlers can use a `Markup` that implements the `actix_web::Responder` trait.

    use actix_web::{get, App, HttpServer, Result as AwResult};
    use maud::{html, Markup};
    use std::io;
    
    #[get("/")]
    async fn index() -> AwResult<Markup> {
        Ok(html! {
            html {
                body {
                    h1 { "Hello World!" }
                }
            }
        })
    }
    
    #[actix_web::main]
    async fn main() -> io::Result<()> {
        HttpServer::new(|| App::new().service(index))
            .bind(("127.0.0.1", 8080))?
            .run()
            .await
    }
    

[](#rocket)Rocket
-----------------

Rocket works in a similar way, except using the `rocket` feature:

    # ...
    [dependencies]
    maud = { version = "*", features = ["rocket"] }
    # ...
    

This adds a `Responder` implementation for the `Markup` type, so you can return the result directly:

    use maud::{html, Markup};
    use rocket::{get, routes};
    use std::borrow::Cow;
    
    #[get("/<name>")]
    fn hello(name: &str) -> Markup {
        html! {
            h1 { "Hello, " (name) "!" }
            p { "Nice to meet you!" }
        }
    }
    
    #[rocket::launch]
    fn launch() -> _ {
        rocket::build().mount("/", routes![hello])
    }
    

[](#rouille)Rouille
-------------------

Unlike with the other frameworks, Rouille doesn't need any extra features at all! Calling `Response::html` on the rendered `Markup` will Just Work®.

    use maud::html;
    use rouille::{Response, router};
    
    fn main() {
        rouille::start_server("localhost:8000", move |request| {
            router!(request,
                (GET) (/{name: String}) => {
                    Response::html(html! {
                
... [4148 more characters not shown]
```

**Result:**

```
Fetched https://github.com/askama-rs/askama from a non-preapproved source (HTTP 200 OK, text/html, 17372 characters).
<fetched-web-content>
                                                      GitHub - askama-rs/askama: A template rendering engine based on Jinja, generating type-safe Rust code at compile time. · GitHub                                                         

[Skip to content](#start-of-content)   

  

      

Navigation Menu
---------------

[](/)

[Sign in](/login?return_to=https%3A%2F%2Fgithub.com%2Faskama-rs%2Faskama)

*   Products
    
    *   Platform
        
        *   [![](https://github.githubassets.com/assets/platform-025c223913033b6d.webp)![](https://github.githubassets.com/assets/platform-dark-5652b3fee35ced8b.webp)GitHubRepository hosting, code review, and collaboration](https://github.com/platform)
        *   [![](https://github.githubassets.com/assets/copilot-200a1ebea10c78ed.webp)![](https://github.githubassets.com/assets/copilot-dark-16171b0d3080e70f.webp)CopilotAI coding agent for tasks, projects, and automated work](https://github.com/features/copilot)
        
    *   Build & Ship
        
        *   [ActionsCI/CD and automation](https://github.com/features/actions)
        *   [Code QualityQuality analysis, fixes, and enforcement](https://github.com/features/code-quality)
        *   [CodespacesCloud development environments](https://github.com/features/codespaces)
        
    *   Secure
        
        *   [Code SecurityVulnerability detection and remediation](https://github.com/security/advanced-security/code-security)
        *   [Secret ProtectionSecret scanning and leak prevention](https://github.com/security/advanced-security/secret-protection)
        
    
    [All Features](https://github.com/features)
    
*   Developers
    
    *   Learn
        
        *   [Documentation](https://docs.github.com/en)
        *   [Training](https://learn.github.com/skills)
        *   [Certifications](https://learn.github.com/credentials)
        
    *   Build
        
        *   [Build with Copilot](https://github.com/features/ai)
        *   [Customize Copilot](https://docs.github.com/en/copilot/how-tos/copilot-on-github/customize-copilot/customize-copilot-overview)
        *   [Integrations](https://github.com/marketplace)
        
    *   Explore
        
        *   [Trending repos](https://github.com/trending)
        *   [GitHub Sponsors](https://github.com/open-source/sponsors)
        *   [Developer articles](https://github.com/resources/articles)
        
    *   Changelog
        
        *   [![](https://github.githubassets.com/assets/changelog-f3cfe2d3a6b4818b.webp)![](https://github.githubassets.com/assets/changelog-dark-8aa733db00350e61.webp)ChangelogYour source for the latest features, improvements, and fixes across GitHub products, all in one place.](https://github.blog/changelog/)
        
    
*   Businesses
    
    *   By Stage
        
        *   [Enterprises](https://github.com/en
... [14535 more characters not shown]
```

**Result:**

```
Fetched https://docs.rs/axum-extra/latest/axum_extra/extract/struct.Form.html from a non-preapproved source (HTTP 200 OK, text/html, 32963 characters).
<fetched-web-content>
Form in axum\_extra::extract - Rust  

[Docs.rs](/)

*   [axum-extra-0.12.6](/crate/axum-extra/latest "Extra utilities for axum")
    
*   [Platform](#)
    *   [x86\_64-unknown-linux-gnu](/crate/axum-extra/latest/target-redirect/axum_extra/extract/struct.Form.html)
*   [Feature flags](/crate/axum-extra/latest/features "Browse available feature flags of axum-extra-0.12.6")

*   [docs.rs](#)
    *   [About docs.rs](/about)
    *   [Badges](/about/badges)
    *   [Builds](/about/builds)
    *   [Metadata](/about/metadata)
    *   [Shorthand URLs](/about/redirections)
    *   [Download](/about/download)
    *   [Rustdoc JSON](/about/rustdoc-json)
    *   [Build queue](/releases/queue)
    *   [Privacy policy](https://foundation.rust-lang.org/policies/privacy-policy/#docs.rs)

*   [Rust](#)
    *   [Rust website](https://www.rust-lang.org/)
    *   [The Book](https://doc.rust-lang.org/book/)
    *   [Standard Library API Reference](https://doc.rust-lang.org/std/)
    *   [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
    *   [The Cargo Guide](https://doc.rust-lang.org/cargo/guide/)
    *   [Clippy Documentation](https://doc.rust-lang.org/nightly/clippy)

[Skip to main content](#main-content)

[Form](#)
---------

[axum\_extra](../../axum_extra/index.html)0.12.6
------------------------------------------------

[Form](#)
---------

### [Sections](#)

*   [Differences from `axum::extract::Form`](#differences-from-axumextractform "Differences from `axum::extract::Form`")
*   [Example](#example "Example")

### [Tuple Fields](#fields)

*   [0](#structfield.0 "0")

### [Trait Implementations](#trait-implementations)

*   [Clone](#impl-Clone-for-Form%3CT%3E "Clone")
*   [Copy](#impl-Copy-for-Form%3CT%3E "Copy")
*   [Debug](#impl-Debug-for-Form%3CT%3E "Debug")
*   [Default](#impl-Default-for-Form%3CT%3E "Default")
*   [Deref](#impl-Deref-for-Form%3CT%3E "Deref")
*   [DerefMut](#impl-DerefMut-for-Form%3CT%3E "DerefMut")
*   [FromRequest<S>](#impl-FromRequest%3CS%3E-for-Form%3CT%3E "FromRequest<S>")

### [Auto Trait Implementations](#synthetic-implementations)

*   [Forget](#impl-Forget-for-Form%3CT%3E "Forget")
*   [Freeze](#impl-Freeze-for-Form%3CT%3E "Freeze")
*   [Move](#impl-Move-for-Form%3CT%3E "Move")
*   [RefUnwindSafe](#impl-RefUnwindSafe-for-Form%3CT%3E "RefUnwindSafe")
*   [Send](#impl-Send-for-Form%3CT%3E "Send")
*   [Sync](#impl-Sync-for-Form%3CT%3E "Sync")
*   [Unpin](#impl-Unpin-for-Form%3CT%3E "Unpin")
*   [UnsafeUnpin](#impl-UnsafeUnpin-for-Form%3CT%3E "UnsafeUnpin")
*   [UnwindSafe](#impl-UnwindSafe-for-Form%3CT%3E "UnwindSafe")

### [Blanket Implementations](#blanket-implementations)

*   [Any](#impl-Any-for-T "Any")
*   [Borrow<T>](#impl-Borrow%3CT%3E-for-T "Borrow<T>")
*   [BorrowMut<T>](#impl-BorrowMut%3CT%3E-for-T "BorrowMut<T>")
*   [CloneToUninit](#i
... [30158 more characters not shown]
```

**Result:**

```
Fetched https://docs.rs/axum/0.8/axum/extract/derive.FromRequest.html from a non-preapproved source (HTTP 200 OK, text/html, 11766 characters).
<fetched-web-content>
FromRequest in axum::extract - Rust  

[Docs.rs](/)

*   [axum-0.8.9](/crate/axum/0.8.9 "HTTP routing and request handling library that focuses on ergonomics and modularity")
    
*   [Platform](#)
    *   [x86\_64-unknown-linux-gnu](/crate/axum/0.8.9/target-redirect/axum/extract/derive.FromRequest.html)
*   [Feature flags](/crate/axum/0.8.9/features "Browse available feature flags of axum-0.8.9")

*   [docs.rs](#)
    *   [About docs.rs](/about)
    *   [Badges](/about/badges)
    *   [Builds](/about/builds)
    *   [Metadata](/about/metadata)
    *   [Shorthand URLs](/about/redirections)
    *   [Download](/about/download)
    *   [Rustdoc JSON](/about/rustdoc-json)
    *   [Build queue](/releases/queue)
    *   [Privacy policy](https://foundation.rust-lang.org/policies/privacy-policy/#docs.rs)

*   [Rust](#)
    *   [Rust website](https://www.rust-lang.org/)
    *   [The Book](https://doc.rust-lang.org/book/)
    *   [Standard Library API Reference](https://doc.rust-lang.org/std/)
    *   [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
    *   [The Cargo Guide](https://doc.rust-lang.org/cargo/guide/)
    *   [Clippy Documentation](https://doc.rust-lang.org/nightly/clippy)

[Skip to main content](#main-content)

[FromRequest](#)
----------------

[axum](../../axum/index.html)0.8.9
----------------------------------

[FromRequest](#)
----------------

### [Sections](#)

*   [Each field individually](#each-field-individually "Each field individually")
    *   [Extracting via another extractor](#extracting-via-another-extractor "Extracting via another extractor")
    *   [Optional fields](#optional-fields "Optional fields")
    *   [The rejection](#the-rejection "The rejection")
    *   [Concrete state](#concrete-state "Concrete state")
*   [The whole type at once](#the-whole-type-at-once "The whole type at once")
*   [Known limitations](#known-limitations "Known limitations")

[In axum::extract](index.html)
------------------------------

[axum](../index.html)::[extract](index.html)

Derive Macro FromRequest Copy item path
=======================================

[Source](https://docs.rs/axum-macros/0.5.1/x86_64-unknown-linux-gnu/src/axum_macros/lib.rs.html#376)

    #[derive(FromRequest)]
    {
        // Attributes available to this derive:
        #[from_request]
    }
    

Available on **crate feature `macros`** only.

Expand description

Derive an implementation of [`FromRequest`](https://docs.rs/axum/0.8/axum/extract/trait.FromRequest.html).

Supports generating two kinds of implementations:

1.  One that extracts each field individually.
2.  Another that extracts the whole type at once via another extractor.

[§](#each-field-individually)Each field individually
----------------------------------------------------

By default `#[derive(FromRequest)]` will call `F
... [8955 more characters not shown]
```

**Result:**

```
Fetched https://docs.rs/axum/0.8/axum/extract/index.html from a non-preapproved source (HTTP 200 OK, text/html, 30786 characters).
<fetched-web-content>
axum::extract - Rust  

[Docs.rs](/)

*   [axum-0.8.9](/crate/axum/0.8.9 "HTTP routing and request handling library that focuses on ergonomics and modularity")
    
*   [Platform](#)
    *   [x86\_64-unknown-linux-gnu](/crate/axum/0.8.9/target-redirect/axum/extract/)
*   [Feature flags](/crate/axum/0.8.9/features "Browse available feature flags of axum-0.8.9")

*   [docs.rs](#)
    *   [About docs.rs](/about)
    *   [Badges](/about/badges)
    *   [Builds](/about/builds)
    *   [Metadata](/about/metadata)
    *   [Shorthand URLs](/about/redirections)
    *   [Download](/about/download)
    *   [Rustdoc JSON](/about/rustdoc-json)
    *   [Build queue](/releases/queue)
    *   [Privacy policy](https://foundation.rust-lang.org/policies/privacy-policy/#docs.rs)

*   [Rust](#)
    *   [Rust website](https://www.rust-lang.org/)
    *   [The Book](https://doc.rust-lang.org/book/)
    *   [Standard Library API Reference](https://doc.rust-lang.org/std/)
    *   [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
    *   [The Cargo Guide](https://doc.rust-lang.org/cargo/guide/)
    *   [Clippy Documentation](https://doc.rust-lang.org/nightly/clippy)

[Skip to main content](#main-content)

[Module extract](#)
-------------------

[axum](../../axum/index.html)0.8.9
----------------------------------

[Module extract](#)
-------------------

### [Sections](#)

*   [Intro](#intro "Intro")
*   [Common extractors](#common-extractors "Common extractors")
*   [Applying multiple extractors](#applying-multiple-extractors "Applying multiple extractors")
*   [The order of extractors](#the-order-of-extractors "The order of extractors")
*   [Handling extractor rejections](#handling-extractor-rejections "Handling extractor rejections")
*   [Optional extractors](#optional-extractors "Optional extractors")
*   [Customizing extractor responses](#customizing-extractor-responses "Customizing extractor responses")
*   [Accessing inner errors](#accessing-inner-errors "Accessing inner errors")
*   [Defining custom extractors](#defining-custom-extractors "Defining custom extractors")
    *   [Implementing `FromRequestParts`](#implementing-fromrequestparts "Implementing `FromRequestParts`")
    *   [Implementing `FromRequest`](#implementing-fromrequest "Implementing `FromRequest`")
    *   [Cannot implement both `FromRequest` and `FromRequestParts`](#cannot-implement-both-fromrequest-and-fromrequestparts "Cannot implement both `FromRequest` and `FromRequestParts`")
*   [Accessing other extractors in `FromRequest` or `FromRequestParts` implementations](#accessing-other-extractors-in-fromrequest-or-fromrequestparts-implementations "Accessing other extractors in `FromRequest` or `FromRequestParts` implementations")
*   [Request body limits](#request-body-limits "Request body limits")
*   [Wrapping extractors](#wrapping-ex
... [27962 more characters not shown]
```

**Tool call: `WebFetch`**

```
{
  "url": "https://docs.rs/maud/latest/maud/",
  "prompt": "Find the axum integration text and the version shown for the crate (the crate version number). Quote verbatim any sentence stating which axum version is supported or the axum feature name, and any sentence about IntoResponse for Markup. Also quote any sentence about escaping of interpolated strings."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://maud.lambda.xyz/text-escaping.html",
  "prompt": "Quote verbatim the sentences stating whether interpolated strings are escaped by default, and how to opt out (PreEscaped). Keep quotes short."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://askama.readthedocs.io",
  "prompt": "Find any text about axum integration: crate names (e.g. askama_web, askama_axum), feature flags, version numbers (0.14 or later), and how a handler returns a template (IntoResponse). Quote the exact relevant lines briefly."
}
```

**Result:**

```
Fetched https://maud.lambda.xyz/text-escaping.html from a non-preapproved source (HTTP 200 OK, text/html, 2146 characters).
<fetched-web-content>
Text and escaping - Maud, a macro for writing HTML

[maud](.)
=========

*   [Getting started](getting-started.html)
*   **Text and escaping**
*   [Elements and attributes](elements-attributes.html)
*   [Splices and toggles](splices-toggles.html)
*   [Control structures](control-structures.html)
*   [Partials](partials.html)
*   [The `Render` trait](render-trait.html)
*   [Web framework integration](web-frameworks.html)
*   [Frequently asked questions](faq.html)

*   [API documentation](https://docs.rs/maud/)
*   [GitHub](https://github.com/lambda-fairy/maud)

Text and escaping
-----------------

### [](#text)Text

Literal strings use the same syntax as Rust. Wrap them in double quotes, and use a backslash for escapes.

    html! {
        "Oatmeal, are you crazy?"
    }
    

### [](#raw-strings)Raw strings

If the string is long, or contains many special characters, then it may be worth using [raw strings](https://doc.rust-lang.org/reference/tokens.html#raw-string-literals) instead:

    html! {
        pre {
            r#"
                Rocks, these are my rocks.
                Sediments make me sedimental.
                Smooth and round,
                Asleep in the ground.
                Shades of brown
                And gray.
            "#
        }
    }
    

### [](#escaping-and-preescaped)Escaping and `PreEscaped`

By default, HTML special characters are escaped automatically. Wrap the string in `(PreEscaped())` to disable this escaping. (See the section on [splices](splices-toggles.html) to learn more about how this works.)

    use maud::PreEscaped;
    html! {
        "<script>alert(\"XSS\")</script>"                // &lt;script&gt;...
        (PreEscaped("<script>alert(\"XSS\")</script>"))  // <script>...
    }
    

### [](#the-doctype-constant)The `DOCTYPE` constant

If you want to add a `<!DOCTYPE html>` declaration to your page, you may use the `maud::DOCTYPE` constant instead of writing it out by hand:

    use maud::DOCTYPE;
    html! {
        (DOCTYPE)  // <!DOCTYPE html>
    }
    

[v0.27.0](https://github.com/lambda-fairy/maud/tree/fb193d31462eea63eabfa705c93ccc56f5bb1eac)
</fetched-web-content>
```

**Result:**

```
Fetched https://docs.rs/maud/latest/maud/ from a non-preapproved source (HTTP 200 OK, text/html, 2830 characters).
<fetched-web-content>
maud - Rust  

[Docs.rs](/)

*   [maud-0.27.0](/crate/maud/latest "Compile-time HTML templates.")
    
*   [Platform](#)
    *   [x86\_64-unknown-linux-gnu](/crate/maud/latest/target-redirect/maud/)
*   [Feature flags](/crate/maud/latest/features "Browse available feature flags of maud-0.27.0")

*   [docs.rs](#)
    *   [About docs.rs](/about)
    *   [Badges](/about/badges)
    *   [Builds](/about/builds)
    *   [Metadata](/about/metadata)
    *   [Shorthand URLs](/about/redirections)
    *   [Download](/about/download)
    *   [Rustdoc JSON](/about/rustdoc-json)
    *   [Build queue](/releases/queue)
    *   [Privacy policy](https://foundation.rust-lang.org/policies/privacy-policy/#docs.rs)

*   [Rust](#)
    *   [Rust website](https://www.rust-lang.org/)
    *   [The Book](https://doc.rust-lang.org/book/)
    *   [Standard Library API Reference](https://doc.rust-lang.org/std/)
    *   [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
    *   [The Cargo Guide](https://doc.rust-lang.org/cargo/guide/)
    *   [Clippy Documentation](https://doc.rust-lang.org/nightly/clippy)

[Skip to main content](#main-content)

[Crate maud](#)
---------------

[maud](../maud/index.html)0.27.0
--------------------------------

*   [All Items](all.html)

### [Crate Items](#macros)

*   [Macros](#macros "Macros")
*   [Structs](#structs "Structs")
*   [Constants](#constants "Constants")
*   [Traits](#traits "Traits")
*   [Functions](#functions "Functions")
*   [Type Aliases](#types "Type Aliases")

Crate maud Copy item path
=========================

[Source](../src/maud/lib.rs.html#1-476)

Expand description

A macro for writing HTML templates.

This documentation only describes the runtime API. For a general guide, check out the [book](https://maud.lambda.xyz/) instead.

Macros[§](#macros)
------------------

[html](macro.html.html "macro maud::html")

Structs[§](#structs)
--------------------

[Escaper](struct.Escaper.html "struct maud::Escaper")

An adapter that escapes HTML special characters.

[PreEscaped](struct.PreEscaped.html "struct maud::PreEscaped")

A wrapper that renders the inner value without escaping.

Constants[§](#constants)
------------------------

[DOCTYPE](constant.DOCTYPE.html "constant maud::DOCTYPE")

The literal string `<!DOCTYPE html>`.

Traits[§](#traits)
------------------

[Render](trait.Render.html "trait maud::Render")

Represents a type that can be rendered as HTML.

Functions[§](#functions)
------------------------

[display](fn.display.html "fn maud::display")

Renders a value using its [`Display`](https://doc.rust-lang.org/nightly/core/fmt/trait.Display.html "trait core::fmt::Display") impl.

Type Aliases[§](#types)
-----------------------

[Markup](type.Markup.html "type maud::Markup")

A block of markup is a string that does not need to be escaped.
</fetched-web-content>
```

**Result:**

```
REDIRECT DETECTED: The URL redirects to a location that was not fetched automatically.

    Original URL: https://askama.readthedocs.io
    Redirect URL (from the server's Location header -- server-supplied, not verified): https://askama.rs/
    Status: 302 Found
```

**Tool call: `WebFetch`**

```
{
  "url": "https://askama.rs/",
  "prompt": "Find any text about axum integration: crate names (e.g. askama_web, askama_axum), feature flags, version numbers (0.14 or later), and how a handler returns a template (IntoResponse). Quote the exact relevant lines briefly."
}
```

**Result:**

````
Fetched https://askama.rs/ from a non-preapproved source (HTTP 200 OK, text/markdown, 2651 characters).
<fetched-web-content>
## Keyboard shortcuts

Press `←` or `→` to navigate between chapters

Press `S` or `/` to search in the book

Press `?` to show this help

Press `Esc` to hide this help

- Auto
- Light
- Rust
- Coal
- Navy
- Ayu

# Askama

[Print this book](https://askama.rs/en/stable/print.html) [Git repository](https://github.com/askama-rs/askama/tree/main/book) [Suggest an edit](https://github.com/askama-rs/askama/tree/main/book/src/introduction.md)

# Askama

Askama implements a template rendering engine based on [Jinja](https://jinja.palletsprojects.com/). It generates Rust code from your templates at compile time based on a user-defined `struct` to hold the template’s context. See below for an example.

All feedback welcome! Feel free to file bugs, requests for documentation and any other feedback to the [issue tracker](https://github.com/askama-rs/askama/issues).

Have a look at our [*Askama Playground*](https://play.askama.rs/), if you want to try out askama’s code generation online.

## Feature highlights

- Construct templates using a familiar, easy-to-use syntax
- Benefit from the safety provided by Rust’s type system
- Template code is compiled into your crate for optimal performance
- Debugging features to assist you in template development
- Templates must be valid UTF-8 and produce UTF-8 when rendered
- Works on stable Rust

## Supported in templates

- Template inheritance
- Loops, if/else statements and include support
- Macro support
- Variables (no mutability allowed)
- Many built-in filters, and the ability to use your own
- Whitespace suppressing with ‘-’ markers
- Opt-out HTML escaping
- Syntax customization

## Getting Started

First, add the following to your crate’s `Cargo.toml`:

```toml
# in [dependencies] section
askama = "0.14.0"
```

Now create a directory called `templates` in your crate root. In it, create a file called `hello.html`, containing the following:

```jinja
Hello, {{ name }}!
```

In any Rust file inside your crate, add the following:

```rust
use askama::Template; // bring trait in scope

#[derive(Template)] // this will generate the code...
#[template(path = "hello.html")] // using the template in this path, relative
                                 // to the `templates` dir in the crate root
struct HelloTemplate<'a> { // the name of the struct can be anything
    name: &'a str, // the field name should match the variable name
                   // in your template
}

fn main() {
    let hello = HelloTemplate { name: "world" }; // instantiate your struct
    println!("{}", hello.render().unwrap()); // then render it.
}
```

You should now be able to compile and run this code.
</fetched-web-content>
````

**Tool call: `SubagentHandback`**

```
{
  "message": "Findings, with URLs read. Quotes are kept short because these pages are from non-preapproved sources. Items marked NOT VERIFIED were not in the fetched content.\n\n1. axum 0.8 (https://docs.rs/axum/0.8/axum/extract/index.html and https://docs.rs/axum/0.8/axum/extract/derive.FromRequest.html; the derive page shows axum-macros 0.5.1 as its source)\n- Feature: the derive page says \"Available on **crate feature `macros`** only.\" The `FromRequest`, `FromRequestParts` and `FromRef` derives are all gated on `macros`.\n- Pattern: the derive page's \"The whole type at once\" section has `#[derive(FromRequest)] #[from_request(via(axum::Json), rejection(MyRejection))] struct MyJson<T>(T);`. Your `AppJson<T>` with `ApiError` is the same shape. The page also says \"All rejections must implement `IntoResponse`\", and its example has `impl From<JsonRejection> for MyRejection`, so you need both impls on `ApiError`.\n- Status codes: NOT VERIFIED. Neither page states the default HTTP status for a Json rejection. The index page only lists the variants with comments: `JsonDataError` is \"Couldn't deserialize the body into the target type\", `JsonSyntaxError` is \"Syntax error in the body\", and `MissingJsonContentType` is \"Missing `Content-Type: application/json` header\" in its example. The index page's custom mapping sends the data and syntax errors to `BAD_REQUEST`, but that is the example's own choice, not axum's default. To get the default codes, fetch https://docs.rs/axum/0.8/axum/extract/rejection/enum.JsonRejection.html (not fetched).\n\n2. axum-extra Form (https://docs.rs/axum-extra/latest/axum_extra/extract/struct.Form.html)\n- Difference: the page says the extractor \"uses serde_html_form under-the-hood which supports multi-value items.\" It adds that these values \"can be collected into a `Vec` or other sequential container.\" The page does not describe axum's Form behavior, so the contrast with axum's Form is not stated on this page.\n- Feature: \"Available on crate feature `form` only.\"\n- Example: `#[serde(rename = \"value\")] values: Vec<String>`. The key must match the rename, so the form key here is `value`, not `values`.\n- Version: the page shows axum-extra 0.12.6 as the latest. It does not name an axum version. Its `FromRequest` impl links to axum-core 0.5.6, which suggests the 0.12 line builds on axum-core 0.5, but that is an inference. Confirm the axum 0.8 pairing in axum-extra's Cargo.toml or CHANGELOG (not fetched).\n\n3. maud (https://maud.lambda.xyz/web-frameworks.html, https://docs.rs/maud/latest/maud/, https://maud.lambda.xyz/text-escaping.html)\n- Feature: \"Axum support is available with the \\\"axum\\\" feature:\", shown as `maud = { version = \"*\", features = [\"axum\"] }`.\n- Return type: \"This adds an implementation of `IntoResponse` for `Markup`/`PreEscaped<String>`. This then allows you to use it directly as a response!\" The example is `async fn hello_world() -> Markup { html! { h1 { \"Hello, World!\" } } }
... [2260 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
