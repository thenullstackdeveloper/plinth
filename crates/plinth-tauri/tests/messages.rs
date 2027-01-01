//! The exact message of each invalid template, as the error card shows it: word for word, the
//! schema's too, with jsonschema's own wording (except the unknown theme's, which Plinth words
//! itself to name every theme of the catalog).
//! Each invalid template in `tests/messages/` breaks one rule and has one row in `GOLDEN`. A row
//! changes only on purpose, saying which premise changed.

use std::path::{Path, PathBuf};

use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_tauri_lib::panel::PANEL_SIZE;
use plinth_tauri_lib::say::{ReasonDto, UiLanguage};
use plinth_tauri_lib::templates::{check_template, Refusal, TemplateFolders, TemplateRefusal};

/// Folders without templates: none of those here says its title.
fn nowhere() -> TemplateFolders {
    let folder = || TemplateDir::new(PathBuf::from("no-such-folder"));
    TemplateFolders {
        builtin: folder(),
        user: folder(),
    }
}

/// Each invalid template, with its message in English and what its card says in Spanish, where one
/// that does not fit has other words, for who does not write templates.
const GOLDEN: &[(&str, &str, &str)] = &[
    (
        "action-folder-unknown.yaml",
        r##"invalid folder reference: boss"##,
        r##"no existe la carpeta `boss`"##,
    ),
    (
        "action-page-unknown.yaml",
        r##"invalid page reference: boss"##,
        r##"no existe la página `boss`"##,
    ),
    (
        "action-removed.yaml",
        r##"unknown action: `wow.world_map` (not in the catalog)"##,
        r##"no existe la acción `wow.world_map`"##,
    ),
    (
        "action-unknown.yaml",
        r##"unknown action: `demo.nope` (not in the catalog)"##,
        r##"no existe la acción `demo.nope`"##,
    ),
    (
        "bad-language.yaml",
        r##"`map` has the language `Es`; a language is written like `es`, `es-ES` or `zh-Hans`"##,
        r##"`map` tiene el idioma `Es`; un idioma se escribe como `es`, `es-ES` o `zh-Hans`"##,
    ),
    (
        "bad-page-language.yaml",
        r##"page `main` has the language `Es`; a language is written like `es`, `es-ES` or `zh-Hans`"##,
        r##"la página `main` tiene el idioma `Es`; un idioma se escribe como `es`, `es-ES` o `zh-Hans`"##,
    ),
    (
        "cells-overlap.yaml",
        r##"components `map` and `other` share a cell on page main"##,
        r##"los botones `map` y `other` comparten una celda en la página `main`"##,
    ),
    (
        "duplicate-id.yaml",
        r##"duplicate component identifier: `map`"##,
        r##"hay más de un botón con el id `map`"##,
    ),
    (
        "fit-page-grid.yaml",
        r##"the theme does not fit the panel: page grid height needs 368px but only 300px are available"##,
        r##"`fit-page-grid` no cabe en esta pantalla: sus botones necesitan 368 píxeles de alto y el panel tiene 300"##,
    ),
    (
        "fit-page-height.yaml",
        r##"the theme does not fit the panel: page grid height needs 368px but only 300px are available"##,
        r##"`fit-page-height` no cabe en esta pantalla: sus botones necesitan 368 píxeles de alto y el panel tiene 300"##,
    ),
    (
        "fit-page-width.yaml",
        r##"the theme does not fit the panel: page grid width needs 800px but only 772px are available"##,
        r##"`fit-page-width` no cabe en esta pantalla: sus botones necesitan 800 píxeles de ancho y junto a la barra lateral hay 772"##,
    ),
    (
        "fit-sidebar-height.yaml",
        r##"the theme does not fit the panel: sidebar height needs 320px but only 300px are available"##,
        r##"`fit-sidebar-height` no cabe en esta pantalla: su barra lateral necesita 320 píxeles de alto y el panel tiene 300"##,
    ),
    (
        "folder-id-duplicate.yaml",
        r##"duplicate folder identifier: `raid`"##,
        r##"hay más de una carpeta con el id `raid`"##,
    ),
    (
        "folder-id-invalid.yaml",
        r##"`Raid` is not a valid folder id: it must start with a lower-case letter"##,
        r##"`Raid` no es válido como id de carpeta: tiene que empezar por una letra minúscula"##,
    ),
    (
        "folder-unreachable.yaml",
        r##"folder `raid` cannot be reached from the pages or the sidebar"##,
        r##"no se puede llegar a la carpeta `raid` desde las páginas ni desde la barra lateral"##,
    ),
    (
        "folder-without-exit.yaml",
        r##"page p0 of folder raid has no way back: put `app.back`, `app.home` or `app.go_to_page` on it or in the sidebar"##,
        r##"no se puede volver desde la página `p0` de la carpeta `raid`: pon `app.back`, `app.home` o `app.go_to_page` en ella o en la barra lateral"##,
    ),
    (
        "gesture-double-tap-quit.yaml",
        r##"`x` cannot have `app.quit` in its double_tap"##,
        r##"`x` no puede tener `app.quit` en su `double_tap`"##,
    ),
    (
        "gesture-on-mouse-guard-button.yaml",
        r##"`mouse` takes only a tap, so it cannot have a long_press"##,
        r##"`mouse` solo admite un toque, así que no puede tener `long_press`"##,
    ),
    (
        "gesture-on-quit-button.yaml",
        r##"`quit` takes only a tap, so it cannot have a long_press"##,
        r##"`quit` solo admite un toque, así que no puede tener `long_press`"##,
    ),
    (
        "gesture-quit.yaml",
        r##"`x` cannot have `app.quit` in its long_press"##,
        r##"`x` no puede tener `app.quit` en su `long_press`"##,
    ),
    (
        "gesture-toggle-lock.yaml",
        r##"`x` cannot have `app.toggle_lock` in its long_press"##,
        r##"`x` no puede tener `app.toggle_lock` en su `long_press`"##,
    ),
    (
        "gesture-toggle-mouse-guard.yaml",
        r##"`x` cannot have `app.toggle_mouse_guard` in its long_press"##,
        r##"`x` no puede tener `app.toggle_mouse_guard` en su `long_press`"##,
    ),
    (
        "gesture-without-tap.yaml",
        r##"`clock` has a `long_press` or a `double_tap` and no tap"##,
        r##"`clock` tiene un `long_press` o un `double_tap`, pero le falta el toque"##,
    ),
    (
        "hold-with-a-list.yaml",
        r##"`run` holds a list of keys; `hold` takes a single key or chord"##,
        r##"`run` mantiene una lista de teclas, y `hold` solo admite una tecla o una combinación"##,
    ),
    (
        "icon-name-in-background.yaml",
        r##"`lucide:map` is an icon of Plinth: it goes in `icon`"##,
        r##"`lucide:map` es un icono de Plinth: va en `icon`"##,
    ),
    (
        "icon-name-in-image.yaml",
        r##"`lucide:map` is an icon of Plinth: it goes in `icon`"##,
        r##"`lucide:map` es un icono de Plinth: va en `icon`"##,
    ),
    (
        "icon-name-malformed.yaml",
        r##"`lucide:Map` is not an icon name: it is `lucide:<name>` or `game:<folder>/<name>`"##,
        r##"`lucide:Map` no es un nombre de icono: se escribe `lucide:<nombre>` o `game:<carpeta>/<nombre>`"##,
    ),
    (
        "icon-name-no-folder.yaml",
        r##"`game:backpack` needs its folder, as in `game:delapouite/backpack`"##,
        r##"a `game:backpack` le falta su carpeta, como en `game:delapouite/backpack`"##,
    ),
    (
        "icon-name-unknown-game.yaml",
        r##"`game:nadie/backpack` is not an icon Plinth has"##,
        r##"Plinth no tiene ningún icono `game:nadie/backpack`"##,
    ),
    (
        "icon-name-unknown.yaml",
        r##"`lucide:mapp` is not an icon Plinth has"##,
        r##"Plinth no tiene ningún icono `lucide:mapp`"##,
    ),
    (
        "image-background-too-large/",
        r##"`images/big.png` is too large for a background: 2049x2049 > 2048x2048"##,
        r##"`images/big.png` es demasiado grande para un fondo: mide 2049x2049 y el máximo es 2048x2048"##,
    ),
    (
        "image-button-too-large/",
        r##"`images/big.png` is too large for a button image: 1025x1025 > 1024x1024"##,
        r##"`images/big.png` es demasiado grande para la imagen de un botón: mide 1025x1025 y el máximo es 1024x1024"##,
    ),
    (
        "image-gif-named-png/",
        r##"`images/x.png` is not a png file"##,
        r##"`images/x.png` no es un archivo png"##,
    ),
    (
        "image-gif-truncated/",
        r##"`images/x.gif` is not supported: truncated"##,
        r##"Plinth no admite `images/x.gif`: el archivo está incompleto"##,
    ),
    (
        "image-icon-too-large/",
        r##"`images/big.png` is too large for an icon: 512x512 > 256x256"##,
        r##"`images/big.png` es demasiado grande para un icono: mide 512x512 y el máximo es 256x256"##,
    ),
    (
        "image-in-single-file.yaml",
        r##"a single-file template cannot reference images; put it in a folder with template.yaml"##,
        r##"una plantilla de un solo archivo no puede usar imágenes; ponla en una carpeta con template.yaml"##,
    ),
    (
        "image-jpeg-truncated/",
        r##"`images/x.jpg` is not supported: truncated"##,
        r##"Plinth no admite `images/x.jpg`: el archivo está incompleto"##,
    ),
    (
        "image-jpeg-unsupported/",
        r##"`images/x.jpg` is not supported: unsupported JPEG"##,
        r##"Plinth no admite `images/x.jpg`: es un tipo de JPEG no compatible"##,
    ),
    (
        "image-not-an-image/",
        r##"`images/text.png` is not a png file"##,
        r##"`images/text.png` no es un archivo png"##,
    ),
    (
        "image-path-bad-part.yaml",
        r##"`images/my image.png` is not a valid image path: each part must start with a letter or a digit and hold only letters, digits, `.`, `_` and `-`, up to 64 characters"##,
        r##"`images/my image.png` no es una ruta de imagen válida: cada parte tiene que empezar por una letra o una cifra y tener solo letras, cifras, `.`, `_` y `-`, hasta 64 caracteres"##,
    ),
    (
        "image-path-extension.yaml",
        r##"`fire` is not a valid image path: it must end in `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` or `.svg`, in lower case"##,
        r##"`fire` no es una ruta de imagen válida: tiene que terminar en `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` o `.svg`, en minúsculas"##,
    ),
    (
        "image-path-parent.yaml",
        r##"`images/../x.png` is not a valid image path: `..` is not allowed"##,
        r##"`images/../x.png` no es una ruta de imagen válida: no puede tener `..`"##,
    ),
    (
        "image-path-reserved-name.yaml",
        r##"`images/con.png` is not a valid image path: it uses a name Windows reserves for a device"##,
        r##"`images/con.png` no es una ruta de imagen válida: usa un nombre que Windows reserva para un dispositivo"##,
    ),
    (
        "image-path-too-many-parts.yaml",
        r##"`a/b/c/d/e.png` is not a valid image path: it has more than 4 parts"##,
        r##"`a/b/c/d/e.png` no es una ruta de imagen válida: tiene más de 4 partes"##,
    ),
    (
        "image-png-first-chunk/",
        r##"`images/x.png` is not supported: the first chunk is not IHDR"##,
        r##"Plinth no admite `images/x.png`: su primer bloque no es IHDR"##,
    ),
    (
        "image-png-named-webp/",
        r##"`images/stone.webp` is not a webp file"##,
        r##"`images/stone.webp` no es un archivo webp"##,
    ),
    (
        "image-png-truncated/",
        r##"`images/x.png` is not supported: truncated"##,
        r##"Plinth no admite `images/x.png`: el archivo está incompleto"##,
    ),
    (
        "image-png-zero-size/",
        r##"`images/x.png` is not supported: zero size"##,
        r##"Plinth no admite `images/x.png`: su tamaño es cero"##,
    ),
    (
        "image-svg-named-png/",
        r##"`images/x.png` is not a png file"##,
        r##"`images/x.png` no es un archivo png"##,
    ),
    (
        "image-svg-no-namespace/",
        r##"`images/x.svg` is not supported: no SVG namespace"##,
        r##"Plinth no admite `images/x.svg`: le falta el espacio de nombres de SVG"##,
    ),
    (
        "image-svg-no-size/",
        r##"`images/x.svg` is not supported: zero size"##,
        r##"Plinth no admite `images/x.svg`: su tamaño es cero"##,
    ),
    (
        "image-webp-first-chunk/",
        r##"`images/x.webp` is not supported: the first chunk is not VP8, VP8L or VP8X"##,
        r##"Plinth no admite `images/x.webp`: su primer bloque no es VP8, VP8L ni VP8X"##,
    ),
    (
        "image-webp-riff-size/",
        r##"`images/x.webp` is not supported: the RIFF size does not match the file"##,
        r##"Plinth no admite `images/x.webp`: el tamaño que indica RIFF no es el del archivo"##,
    ),
    (
        "image-webp-vp8-not-key-frame/",
        r##"`images/x.webp` is not supported: the VP8 frame is not a key frame"##,
        r##"Plinth no admite `images/x.webp`: su fotograma VP8 no es un fotograma clave"##,
    ),
    (
        "image-webp-vp8l-no-signature/",
        r##"`images/x.webp` is not supported: the VP8L signature is missing"##,
        r##"Plinth no admite `images/x.webp`: le falta la firma VP8L"##,
    ),
    (
        "keys-modifier-twice.yaml",
        r##"`shift+shift+1`: key 42 appears twice in a chord"##,
        r##"en `shift+shift+1`, la tecla 42 está dos veces"##,
    ),
    (
        "keys-not-a-modifier.yaml",
        r##"`a` in `a+b` is not a modifier (shift, ctrl, alt, win)"##,
        r##"en `a+b`, `a` no es un modificador (shift, ctrl, alt, win)"##,
    ),
    (
        "keys-two-ways.yaml",
        r##"`map` has `languages` and keys by language; write it one way"##,
        r##"`map` tiene `languages` y además teclas por idiomas; usa solo una de las dos formas"##,
    ),
    (
        "keys-unknown-name.yaml",
        r##"unknown key name `f25` in `f25`"##,
        r##"en `f25`, `f25` no es el nombre de ninguna tecla"##,
    ),
    (
        "keys-without-english.yaml",
        r##"`map` has keys by language without English; add `en`"##,
        r##"`map` tiene teclas por idiomas sin el inglés; añade `en`"##,
    ),
    (
        "language-adds-a-tap.yaml",
        r##"`clock` has no tap and its language `es` gives one"##,
        r##"`clock` no tiene toque, pero su idioma `es` le da uno"##,
    ),
    (
        "language-quit-in-steps.yaml",
        r##"`map` cannot have `app.quit` in its steps (language `es`)"##,
        r##"`map` no puede tener `app.quit` en sus pasos (idioma `es`)"##,
    ),
    (
        "language-unknown-folder.yaml",
        r##"invalid folder reference: boss (language `es`)"##,
        r##"no existe la carpeta `boss` (idioma `es`)"##,
    ),
    (
        "launch-bad-name.yaml",
        r##"unknown action: `app.launch:Notes` (not in the catalog)"##,
        r##"no existe la acción `app.launch:Notes`"##,
    ),
    (
        "launch-in-steps.yaml",
        r##"`x` cannot have `app.launch` in its steps"##,
        r##"`x` no puede tener `app.launch` en sus pasos"##,
    ),
    (
        "lock-disabled-when-locked.yaml",
        r##"`lock` toggles the lock, so it cannot be disabled when locked"##,
        r##"`lock` es el botón del bloqueo, así que no puede desactivarse con el panel bloqueado"##,
    ),
    (
        "loop-every-too-short.yaml",
        r##"`farm` repeats every 5 ms; the least is 10 ms"##,
        r##"`farm` se repite cada 5 ms, y el mínimo es de 10 ms"##,
    ),
    (
        "loop-panel-step.yaml",
        r##"`farm` cannot have `app.next_page` in its loop"##,
        r##"`farm` no puede tener `app.next_page` en su `loop`"##,
    ),
    (
        "loop-too-slow.yaml",
        r##"`farm` takes 3030 ms, more than the 3000 ms a press may take"##,
        r##"`farm` tarda 3030 ms, más de los 3000 ms que puede durar una pulsación"##,
    ),
    (
        "name-empty.yaml",
        r##"page `world` has an invalid name: it is empty"##,
        r##"el nombre de la página `world` no es válido: está vacío"##,
    ),
    (
        "name-line-break.yaml",
        r##"folder `raid` has an invalid name: it holds a line break"##,
        r##"el nombre de la carpeta `raid` no es válido: tiene un salto de línea"##,
    ),
    (
        "name-too-long.yaml",
        r##"page `party` of folder `marks` has an invalid name: it is longer than 24 characters"##,
        r##"el nombre de la página `party` de la carpeta `marks` no es válido: tiene más de 24 caracteres"##,
    ),
    (
        "nothing-to-do-or-show.yaml",
        r##"`map` neither fires anything nor shows a source"##,
        r##"`map` no hace ni muestra nada"##,
    ),
    (
        "page-id-duplicate.yaml",
        r##"duplicate page identifier: `main`"##,
        r##"hay más de una página con el id `main`"##,
    ),
    (
        "page-id-invalid.yaml",
        r##"`Main` is not a valid page id: it must start with a lower-case letter"##,
        r##"`Main` no es válido como id de página: tiene que empezar por una letra minúscula"##,
    ),
    (
        "panel-background-single-file.yaml",
        r##"a single-file template cannot reference images; put it in a folder with template.yaml"##,
        r##"una plantilla de un solo archivo no puede usar imágenes; ponla en una carpeta con template.yaml"##,
    ),
    (
        "position-col-too-large.yaml",
        r##"invalid numeric field `col`"##,
        r##"el campo numérico `col` no es válido"##,
    ),
    (
        "position-row-too-large.yaml",
        r##"invalid numeric field `row`"##,
        r##"el campo numérico `row` no es válido"##,
    ),
    (
        "repeat-every-too-short.yaml",
        r##"`zoom` repeats every 5 ms; the least is 10 ms"##,
        r##"`zoom` se repite cada 5 ms, y el mínimo es de 10 ms"##,
    ),
    (
        "repeat-with-gestures.yaml",
        r##"`zoom` repeats while held, so it cannot have a long_press or a double_tap"##,
        r##"`zoom` se repite mientras se mantiene pulsado, así que no puede tener `long_press` ni `double_tap`"##,
    ),
    (
        "schema-empty-style.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/style`: {} has less than 1 property"##,
        r##"lo que hay en `/pages/0/components/0/style` no es válido"##,
    ),
    (
        "schema-folder-after-press.yaml",
        r##"the template does not satisfy the schema at `/folders/0/after_press`: "later" is not one of "close", "home" or "stay""##,
        r##""later" no es válido en `/folders/0/after_press`; las opciones son "close", "home", "stay""##,
    ),
    (
        "schema-keys-and-action.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0`: {"action":"demo.open_map","id":"map","keys":"m","label":"Map","position":{"col":0,"row":0}} is valid under more than one of the schemas listed in the 'oneOf' keyword"##,
        r##"lo que hay en `/pages/0/components/0` no es válido"##,
    ),
    (
        "schema-keys-not-text.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/keys/es`: 3 is not valid under any of the schemas listed in the 'oneOf' keyword"##,
        r##"lo que hay en `/pages/0/components/0/keys/es` no es válido"##,
    ),
    (
        "schema-language-two-actions.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/languages/es`: {"required":["keys","action"]} is not allowed for {"action":"demo.open_map","keys":"n"}"##,
        r##"lo que hay en `/pages/0/components/0/languages/es` no es válido"##,
    ),
    (
        "schema-long-press-ms-too-long.yaml",
        r##"the template does not satisfy the schema at `/gestures/long_press_ms`: 1501 is greater than the maximum of 1500"##,
        r##"el valor de `/gestures/long_press_ms` está fuera del rango permitido"##,
    ),
    (
        "schema-missing-page-id.yaml",
        r##"the template does not satisfy the schema at `/pages/0`: "id" is a required property"##,
        r##"falta `id` en `/pages/0`"##,
    ),
    (
        "schema-missing-position.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0`: "position" is a required property"##,
        r##"falta `position` en `/pages/0/components/0`"##,
    ),
    (
        "schema-missing-version.yaml",
        r##"the template does not satisfy the schema at ``: "schema_version" is a required property"##,
        r##"falta `schema_version` en la raíz de la plantilla"##,
    ),
    (
        "schema-steps-wait-too-long.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/steps/0`: {"wait_ms":3001} is not valid under any of the schemas listed in the 'oneOf' keyword"##,
        r##"lo que hay en `/pages/0/components/0/steps/0` no es válido"##,
    ),
    (
        "schema-text-bad-language.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/label`: "Es" does not match "^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$""##,
        r##""Es" no tiene el formato que se espera en `/pages/0/components/0/label`"##,
    ),
    (
        "schema-text-empty.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/label`: {} has less than 1 property"##,
        r##"lo que hay en `/pages/0/components/0/label` no es válido"##,
    ),
    (
        "schema-text-not-text.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/label/es`: 3 is not of type "string""##,
        r##"`/pages/0/components/0/label/es` tiene que ser de tipo texto"##,
    ),
    (
        "schema-theme-value-shape.yaml",
        r##"the template does not satisfy the schema at `/theme/color.button.background.rest`: "#1e1e2e;" is not valid under any of the schemas listed in the 'oneOf' keyword"##,
        r##"lo que hay en `/theme/color.button.background.rest` no es válido"##,
    ),
    (
        "schema-unknown-field.yaml",
        r##"the template does not satisfy the schema at ``: Additional properties are not allowed ('glow' was unexpected)"##,
        r##"en la raíz de la plantilla hay un campo desconocido: `glow`"##,
    ),
    (
        "schema-unknown-theme.yaml",
        r##"the template does not satisfy the schema at `/theme`: "paper" is not one of "default", "neon", "mosaico", "continuo", "arte" or "cristal""##,
        r##""paper" no es válido en `/theme`; las opciones son "default", "neon", "mosaico", "continuo", "arte", "cristal""##,
    ),
    (
        "schema-unknown-tone.yaml",
        r##"the template does not satisfy the schema at `/pages/0/components/0/tone`: "red" is not one of "accent", "danger" or 10 other candidates"##,
        r##""red" no es válido en `/pages/0/components/0/tone`; las opciones son "accent", "danger", "warning", "success", "info", "muted", "group-1", "group-2", "group-3", "group-4", "group-5", "group-6""##,
    ),
    (
        "show-bad-clock-format.yaml",
        r##"`clock` has the clock format `hh:mm`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space"##,
        r##"`clock` tiene el formato de reloj `hh:mm`; se escribe con HH, mm, ss, dd, MM, yyyy y `:`, `/`, `-`, `.` o un espacio"##,
    ),
    (
        "show-condition-value-for-cpu.yaml",
        r##"`cpu` has a state with `value` for `system.cpu`, which takes `when`"##,
        r##"`cpu` tiene un estado con `value` para `system.cpu`, que usa `when`"##,
    ),
    (
        "show-condition-when-for-toggle.yaml",
        r##"`mode` has a state with `when` for `self.toggle`, which takes `value`"##,
        r##"`mode` tiene un estado con `when` para `self.toggle`, que usa `value`"##,
    ),
    (
        "show-in-state.yaml",
        r##"`cpu` takes 3030 ms, more than the 3000 ms a press may take (state 2)"##,
        r##"`cpu` tarda 3030 ms, más de los 3000 ms que puede durar una pulsación (estado 2)"##,
    ),
    (
        "show-on-panel-action.yaml",
        r##"`clock` cannot `show` a source: its tap is a panel action"##,
        r##"`clock` no puede tener `show`: su toque es una acción del panel"##,
    ),
    (
        "show-panel-action-in-state.yaml",
        r##"`cpu` has a state whose tap is a panel action; a state only sends keys (state 1)"##,
        r##"el toque de un estado de `cpu` es una acción del panel, y un estado solo envía teclas (estado 1)"##,
    ),
    (
        "show-param-not-for-source.yaml",
        r##"`clock` gives `unit` to `clock`, which does not take it"##,
        r##"`clock` le da `unit` a `clock`, que no lo admite"##,
    ),
    (
        "show-refresh-not-for-source.yaml",
        r##"`mode` gives `every_ms` to `self.toggle`, which changes on a tap"##,
        r##"`mode` le da `every_ms` a `self.toggle`, que cambia con un toque"##,
    ),
    (
        "show-state-adds-a-tap.yaml",
        r##"`cpu` has a state with a tap and no tap of its own"##,
        r##"un estado de `cpu` tiene toque, pero el botón no"##,
    ),
    (
        "show-states-not-for-source.yaml",
        r##"`clock` has `states` for `clock`, which shows text"##,
        r##"`clock` tiene `states` para `clock`, que muestra texto"##,
    ),
    (
        "show-tap-in-panel-toggle.yaml",
        r##"`lock` has a state with a tap of its own; its tap is always the same (state 1)"##,
        r##"`lock` tiene un estado con su propio toque, y el suyo es siempre el mismo (estado 1)"##,
    ),
    (
        "show-toggle-without-tap.yaml",
        r##"`mode` shows `self.toggle` and has no tap to switch it"##,
        r##"`mode` muestra `self.toggle`, pero no tiene un toque que lo cambie"##,
    ),
    (
        "show-with-running-action.yaml",
        r##"`clock` cannot `show` a source and `hold`, `loop` or `repeat`"##,
        r##"`clock` no puede tener `show` junto con `hold`, `loop` o `repeat`"##,
    ),
    (
        "sidebar-col-span.yaml",
        r##"`lock` is in the sidebar, which does not allow `col_span`"##,
        r##"`lock` está en la barra lateral, que no admite `col_span`"##,
    ),
    (
        "sidebar-row-span.yaml",
        r##"`lock` is in the sidebar, which does not allow `row_span`"##,
        r##"`lock` está en la barra lateral, que no admite `row_span`"##,
    ),
    (
        "sidebar-sublabel.yaml",
        r##"`lock` is in the sidebar, which does not allow `sublabel`"##,
        r##"`lock` está en la barra lateral, que no admite `sublabel`"##,
    ),
    (
        "sidebar-widget.yaml",
        r##"`cpu` is in the sidebar, which does not allow `widget`"##,
        r##"`cpu` está en la barra lateral, que no admite `widget`"##,
    ),
    (
        "steps-ends-with-wait.yaml",
        r##"`idle` ends its steps with a wait, which does nothing"##,
        r##"los pasos de `idle` terminan con una espera, que no hace nada"##,
    ),
    (
        "steps-hold-with-list.yaml",
        r##"`held` holds a list of keys; `hold_ms` takes a single key or chord"##,
        r##"`held` mantiene una lista de teclas, y `hold_ms` solo admite una tecla o una combinación"##,
    ),
    (
        "steps-quit.yaml",
        r##"`x` cannot have `app.quit` in its steps"##,
        r##"`x` no puede tener `app.quit` en sus pasos"##,
    ),
    (
        "steps-toggle-lock.yaml",
        r##"`x` cannot have `app.toggle_lock` in its steps"##,
        r##"`x` no puede tener `app.toggle_lock` en sus pasos"##,
    ),
    (
        "steps-toggle-mouse-guard.yaml",
        r##"`x` cannot have `app.toggle_mouse_guard` in its steps"##,
        r##"`x` no puede tener `app.toggle_mouse_guard` en sus pasos"##,
    ),
    (
        "steps-too-slow.yaml",
        r##"`slow` takes 3030 ms, more than the 3000 ms a press may take"##,
        r##"`slow` tarda 3030 ms, más de los 3000 ms que puede durar una pulsación"##,
    ),
    (
        "stop-on-key-without-hold.yaml",
        r##"`run` has `stop_on_key` but does not hold a key"##,
        r##"`run` tiene `stop_on_key`, pero no mantiene ninguna tecla"##,
    ),
    (
        "style-fixed-token.yaml",
        r##"invalid style on `map`: theme token `color.quit.background` is fixed and cannot be changed by a template"##,
        r##"el estilo de `map` no es válido: el token `color.quit.background` es fijo y una plantilla no puede cambiarlo"##,
    ),
    (
        "style-kind-colour.yaml",
        r##"invalid style on `map`: theme token `color.button.background.rest` expects a colour like "#1e1e2e", or "#1e1e2e80" with transparency"##,
        r##"el estilo de `map` no es válido: el valor del token `color.button.background.rest` tiene que ser un color, como "#1e1e2e", o "#1e1e2e80" con transparencia"##,
    ),
    (
        "style-token-not-allowed.yaml",
        r##"invalid style on `map`: theme token `size.button.min` cannot be set on one button; its `style` only takes `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, `color.button.background.pressed`, `color.button.icon.rest`, `color.button.halo.rest`, `color.button.shadow` and `color.button.chip.background.rest`"##,
        r##"el estilo de `map` no es válido: un botón no puede cambiar el token `size.button.min`; su `style` solo admite `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, `color.button.background.pressed`, `color.button.icon.rest`, `color.button.halo.rest`, `color.button.shadow` y `color.button.chip.background.rest`"##,
    ),
    (
        "style-unknown-token.yaml",
        r##"invalid style on `map`: unknown theme token `color.button.nope`"##,
        r##"el estilo de `map` no es válido: no existe el token `color.button.nope`"##,
    ),
    (
        "text-page-two-ways.yaml",
        r##"page `main` has `languages` and a text by language; write it one way"##,
        r##"la página `main` tiene `languages` y además un texto por idiomas; usa solo una de las dos formas"##,
    ),
    (
        "text-page-without-english.yaml",
        r##"page `main` has a text by language without English; add `en`"##,
        r##"la página `main` tiene un texto por idiomas sin el inglés; añade `en`"##,
    ),
    (
        "text-two-ways.yaml",
        r##"`map` has `languages` and a text by language; write it one way"##,
        r##"`map` tiene `languages` y además un texto por idiomas; usa solo una de las dos formas"##,
    ),
    (
        "text-without-english.yaml",
        r##"`map` has a text by language without English; add `en`"##,
        r##"`map` tiene un texto por idiomas sin el inglés; añade `en`"##,
    ),
    (
        "theme-fixed-token.yaml",
        r##"invalid theme: theme token `color.quit.background` is fixed and cannot be changed by a template"##,
        r##"el tema no es válido: el token `color.quit.background` es fijo y una plantilla no puede cambiarlo"##,
    ),
    (
        "theme-kind-colour.yaml",
        r##"invalid theme: theme token `color.button.background.rest` expects a colour like "#1e1e2e", or "#1e1e2e80" with transparency"##,
        r##"el tema no es válido: el valor del token `color.button.background.rest` tiene que ser un color, como "#1e1e2e", o "#1e1e2e80" con transparencia"##,
    ),
    (
        "theme-kind-dimension.yaml",
        r##"invalid theme: theme token `size.button.min` expects a dimension in whole pixels, like "64px""##,
        r##"el tema no es válido: el valor del token `size.button.min` tiene que ser una medida en píxeles enteros, como "64px""##,
    ),
    (
        "theme-kind-duration.yaml",
        r##"invalid theme: theme token `motion.page-transition.duration` expects a duration in whole milliseconds, like "200ms""##,
        r##"el tema no es válido: el valor del token `motion.page-transition.duration` tiene que ser una duración en milisegundos enteros, como "200ms""##,
    ),
    (
        "theme-kind-font-weight.yaml",
        r##"invalid theme: theme token `font.label.weight` expects a font weight from 1 to 1000 or a name like "bold""##,
        r##"el tema no es válido: el valor del token `font.label.weight` tiene que ser un grosor de letra de 1 a 1000 o un nombre como "bold""##,
    ),
    (
        "theme-kind-number.yaml",
        r##"invalid theme: theme token `font.label.line-height` expects a number with at most two decimals, like 1.2"##,
        r##"el tema no es válido: el valor del token `font.label.line-height` tiene que ser un número con dos decimales como máximo, por ejemplo 1.2"##,
    ),
    (
        "theme-range-dimension.yaml",
        r##"invalid theme: theme token `size.button.min`: 40px is outside the allowed range 44px to 96px"##,
        r##"el tema no es válido: el valor del token `size.button.min` es 40px y tiene que estar entre 44px y 96px"##,
    ),
    (
        "theme-range-duration.yaml",
        r##"invalid theme: theme token `motion.page-transition.duration`: 500ms is outside the allowed range 0ms to 400ms"##,
        r##"el tema no es válido: el valor del token `motion.page-transition.duration` es 500ms y tiene que estar entre 0ms y 400ms"##,
    ),
    (
        "theme-range-font-weight.yaml",
        r##"invalid theme: theme token `font.label.weight`: 200 is outside the allowed range 300 to 900"##,
        r##"el tema no es válido: el valor del token `font.label.weight` es 200 y tiene que estar entre 300 y 900"##,
    ),
    (
        "theme-range-number.yaml",
        r##"invalid theme: theme token `font.label.line-height`: 1.8 is outside the allowed range 1 to 1.6"##,
        r##"el tema no es válido: el valor del token `font.label.line-height` es 1.8 y tiene que estar entre 1 y 1.6"##,
    ),
    (
        "theme-text-alpha.yaml",
        r##"invalid theme: theme token `color.button.text.rest` is a text or icon colour and must be opaque, like "#e6e8f0""##,
        r##"el tema no es válido: el token `color.button.text.rest` es un color de texto o de icono y tiene que ser opaco, como "#e6e8f0""##,
    ),
    (
        "theme-tone-token.yaml",
        r##"invalid theme: theme token `color.tone.danger.text` can only be changed by a theme, not by a template"##,
        r##"el tema no es válido: el token `color.tone.danger.text` solo lo puede cambiar un tema, no una plantilla"##,
    ),
    (
        "theme-unknown-token.yaml",
        r##"invalid theme: unknown theme token `color.button.nope`"##,
        r##"el tema no es válido: no existe el token `color.button.nope`"##,
    ),
    (
        "theme-unquoted-colour.yaml",
        r##"invalid theme: `color.button.background.rest` has no value; a colour must be quoted, like "#1e1e2e", because an unquoted # starts a YAML comment"##,
        r##"el tema no es válido: `color.button.background.rest` no tiene valor; un color va entre comillas, como "#1e1e2e", porque en YAML una # sin comillas empieza un comentario"##,
    ),
    (
        "title-empty.yaml",
        r##"the template has an invalid title: it is empty"##,
        r##"el título de la plantilla no es válido: está vacío"##,
    ),
    (
        "title-line-break.yaml",
        r##"the template has an invalid title: it holds a line break"##,
        r##"el título de la plantilla no es válido: tiene un salto de línea"##,
    ),
    (
        "title-too-long.yaml",
        r##"the template has an invalid title: it is longer than 40 characters"##,
        r##"el título de la plantilla no es válido: tiene más de 40 caracteres"##,
    ),
    (
        "two-running-actions.yaml",
        r##"`run` can have only one of `hold`, `loop` or `repeat`"##,
        r##"`run` solo puede tener uno de estos: `hold`, `loop` o `repeat`"##,
    ),
    (
        "version-leading-zero.yaml",
        r##"format 1.01 is not supported"##,
        r##"Plinth no admite el formato 1.01"##,
    ),
    (
        "version-major-2.yaml",
        r##"format 2 is not supported"##,
        r##"Plinth no admite el formato 2"##,
    ),
    (
        "version-newer-minor.yaml",
        r##"format 1.1 is not supported"##,
        r##"Plinth no admite el formato 1.1"##,
    ),
    (
        "version-unquoted.yaml",
        r##"`schema_version` must be quoted, like "1.0""##,
        r##"`schema_version` tiene que ir entre comillas, como "1.0""##,
    ),
    (
        "widget-param-text.yaml",
        r##"`cpu` gives its widget a `measure` that is not a whole number, `true`, `false` or an option"##,
        r##"`cpu` da a su widget un `measure` que no es un número entero, `true`, `false` ni una opción"##,
    ),
    (
        "widget-with-icon.yaml",
        r##"`cpu` has a `widget`, which does not allow `icon`"##,
        r##"`cpu` tiene un `widget`, que no admite `icon`"##,
    ),
    (
        "widget-with-show.yaml",
        r##"`cpu` has a `widget`, which does not allow `show`"##,
        r##"`cpu` tiene un `widget`, que no admite `show`"##,
    ),
    (
        "widget-with-sublabel.yaml",
        r##"`cpu` has a `widget`, which does not allow `sublabel`"##,
        r##"`cpu` tiene un `widget`, que no admite `sublabel`"##,
    ),
    (
        "yaml-duplicate-key.yaml",
        r##"invalid YAML: pages[0].components[0]: duplicate key `label` at line 5 column 9"##,
        r##"la clave `label` está dos veces en `pages[0].components[0]`, que empieza en la línea 5, columna 9"##,
    ),
    (
        "yaml-syntax.yaml",
        r##"invalid YAML: did not find expected ',' or '}' at line 6 column 1, while parsing a flow mapping at line 5 column 9"##,
        r##"el archivo no es YAML válido: hay un error en la línea 6, columna 1"##,
    ),
];

fn corpus() -> TemplateDir {
    TemplateDir::new(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("messages"),
    )
}

/// What the error card shows for `package`.
fn refusal(package: &TemplatePackage) -> Result<(), String> {
    check_template(package, PANEL_SIZE).map_err(|e| e.to_string())
}

/// The template every fixture starts from, with its sixth line (the page's only button)
/// replaced by `page` and `extra` added at the end.
fn base(page: &str, extra: &str) -> String {
    format!(
        concat!(
            "schema_version: \"1.0\"\n",
            "metadata: {{ game: \"World of Warcraft\", version: \"1.0\", author: \"plinth\" }}\n",
            "pages:\n",
            "  - id: main\n",
            "    components:\n",
            "{page}",
            "sidebar:\n",
            "  default_side: right\n",
            "  components:\n",
            "    - {{ id: lock, position: {{ row: 0, col: 0 }}, action: \"app.toggle_lock\", label: \"Lock\" }}\n",
            "{extra}",
        ),
        page = page,
        extra = extra,
    )
}

/// A fresh folder for `test` under the system temp dir, with a template folder `case/` (its
/// `template.yaml` is `base(page, extra)` and its `images/` is empty) inside.
fn built_dir(test: &str, page: &str, extra: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("plinth-messages-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("case").join("images")).unwrap();
    std::fs::write(root.join("case").join("template.yaml"), base(page, extra)).unwrap();
    root
}

fn read_case(root: &Path) -> TemplatePackage {
    TemplateDir::new(root.to_path_buf()).read("case/").unwrap()
}

/// The 33 bytes of a PNG signature and IHDR chunk for a `width`×`height` image. The CRC is left
/// at zero: the image check does not read it.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes
}

/// The page's only button, `map` at (0, 0), with `rest` after its position.
fn button(rest: &str) -> String {
    format!("      - {{ id: map, position: {{ row: 0, col: 0 }}, {rest} }}\n")
}

#[test]
fn every_message_fixture_gives_its_exact_message() {
    let dir = corpus();
    for (name, expected, _) in GOLDEN {
        let package = dir
            .read(name)
            .unwrap_or_else(|e| panic!("{name} cannot be read: {}", e));
        assert_eq!(refusal(&package), Err(expected.to_string()), "{name}");
    }
}

/// The card of each fixture with Plinth in Spanish: the reason, and the one in English behind it, for
/// who asks for help with it. What only does not fit has nothing behind.
#[test]
fn every_message_is_said_in_spanish_with_its_original() {
    let dir = corpus();
    // None of them says its title: the fixtures are of what is wrong with a template.
    let nowhere = nowhere();
    let mut wrong = Vec::new();
    for (name, english, spanish) in GOLDEN {
        let why = check_template(&dir.read(name).unwrap(), PANEL_SIZE).unwrap_err();
        let fits = !matches!(why, Refusal::DoesNotFit(_));
        let refusal = TemplateRefusal::of(&nowhere, Some(name), why);
        let reason = |message: &str, original: Option<&str>| ReasonDto {
            message: message.into(),
            original: original.map(str::to_string),
        };
        let mut expected = vec![(
            UiLanguage::Spanish,
            reason(spanish, fits.then_some(*english)),
        )];
        if fits {
            expected.push((UiLanguage::English, reason(english, None)));
        }
        for (language, expected) in expected {
            let said = refusal.reason(language);
            if said != expected {
                wrong.push(format!(
                    "{name}, {language:?}\n  said: {said:?}\n  not:  {expected:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_message_fixture_is_in_the_table() {
    let names: Vec<&str> = GOLDEN.iter().map(|(name, _, _)| *name).collect();
    for pair in names.windows(2) {
        assert!(pair[0] < pair[1], "{} is not before {}", pair[0], pair[1]);
    }
    assert_eq!(corpus().list().unwrap(), names);
}

#[cfg(unix)]
#[test]
fn a_linked_image_leaves_the_template_folder() {
    let root = built_dir(
        "linked",
        &button(r#"keys: "m", image: "images/linked.png""#),
        "",
    );
    std::fs::write(root.join("outside.png"), png(1, 1)).unwrap();
    std::os::unix::fs::symlink(
        root.join("outside.png"),
        root.join("case").join("images").join("linked.png"),
    )
    .unwrap();
    assert_eq!(
        refusal(&read_case(&root)),
        Err("`images/linked.png` leaves the template folder".to_string())
    );
}

#[test]
fn a_folder_named_like_an_image_is_not_a_regular_file() {
    let root = built_dir(
        "folder",
        &button(r#"keys: "m", image: "images/folder.png""#),
        "",
    );
    std::fs::create_dir(root.join("case").join("images").join("folder.png")).unwrap();
    assert_eq!(
        refusal(&read_case(&root)),
        Err("`images/folder.png` is not a regular file".to_string())
    );
}

#[test]
fn a_missing_image_could_not_be_read() {
    let root = built_dir(
        "missing",
        &button(r#"keys: "m", image: "images/missing.png""#),
        "",
    );
    assert_eq!(
        refusal(&read_case(&root)),
        Err(format!(
            "`images/missing.png` could not be read: {}",
            std::io::Error::from_raw_os_error(2)
        ))
    );
}

#[test]
fn an_svg_loads_and_xml_of_another_root_is_not_a_svg_file() {
    let root = built_dir("svg", &button(r#"keys: "m", image: "images/x.svg""#), "");
    let file = root.join("case").join("images").join("x.svg");
    std::fs::write(
        &file,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/></svg>"#,
    )
    .unwrap();
    assert_eq!(refusal(&read_case(&root)), Ok(()));
    std::fs::write(
        &file,
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>"#,
    )
    .unwrap();
    assert_eq!(
        refusal(&read_case(&root)),
        Err("`images/x.svg` is not a svg file".to_string())
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_image_file_over_its_limit_is_too_large() {
    let root = built_dir(
        "heavy",
        &button(r#"keys: "m", icon: "images/heavy.png""#),
        "",
    );
    std::fs::write(
        root.join("case").join("images").join("heavy.png"),
        vec![0u8; 262_145],
    )
    .unwrap();
    assert_eq!(
        refusal(&read_case(&root)),
        Err("`images/heavy.png` is too large: 262145 bytes > 262144 bytes".to_string())
    );
}

#[test]
fn an_image_reused_where_it_is_too_heavy_is_too_large_for_that_use() {
    let root = built_dir(
        "reused",
        &button(r#"keys: "m", icon: "images/heavy.png""#),
        "background: { image: \"images/heavy.png\" }\n",
    );
    let mut bytes = png(1, 1);
    bytes.extend_from_slice(&299_955u32.to_be_bytes());
    bytes.extend_from_slice(b"zzZz");
    bytes.extend_from_slice(&vec![0u8; 299_955]);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(bytes.len(), 300_000);
    std::fs::write(root.join("case").join("images").join("heavy.png"), bytes).unwrap();
    assert_eq!(
        refusal(&read_case(&root)),
        Err("`images/heavy.png` is too large for an icon: 300000 bytes > 262144 bytes".to_string())
    );
}

#[test]
fn more_than_64_images_exceed_the_template_limit() {
    let page: String = (0..=64)
        .map(|i| {
            format!(
                "      - {{ id: b{i}, position: {{ row: 0, col: {i} }}, keys: \"m\", icon: \"images/p{i}.png\" }}\n"
            )
        })
        .collect();
    let root = built_dir("many", &page, "");
    for i in 0..=64 {
        std::fs::write(
            root.join("case").join("images").join(format!("p{i}.png")),
            png(1, 1),
        )
        .unwrap();
    }
    assert_eq!(
        refusal(&read_case(&root)),
        Err("the template's images exceed 64 files or 16 MiB".to_string())
    );
}

/// Each of the ten languages says in its own words that the lock always does the same, with the state it is.
#[test]
fn a_tap_in_a_state_of_the_lock_is_said_in_every_language() {
    let package = corpus().read("show-tap-in-panel-toggle.yaml").unwrap();
    let mut said = std::collections::BTreeSet::new();
    let nowhere = nowhere();
    for language in UiLanguage::ALL {
        let why = check_template(&package, PANEL_SIZE).unwrap_err();
        let refusal = TemplateRefusal::of(&nowhere, Some("show-tap-in-panel-toggle.yaml"), why);
        let message = refusal.reason(language).message;
        assert!(message.contains("`lock`"), "{language:?}: {message}");
        assert!(
            message.contains(" 1)") || message.contains(" 1）"),
            "{language:?}: {message}"
        );
        // A sentence, and not a word put there meanwhile.
        assert!(message.chars().count() > 25, "{language:?}: {message}");
        assert!(
            said.insert(message.clone()),
            "{language:?} repeats {message}"
        );
    }
    assert_eq!(said.len(), 10);
}

/// Each of the ten languages says in its own words what a button with a widget cannot have, and which
/// of its `params` is not understood.
#[test]
fn the_rules_of_a_widget_are_said_in_every_language() {
    let nowhere = nowhere();
    for (name, field) in [
        ("widget-with-show.yaml", "`show`"),
        ("widget-param-text.yaml", "`measure`"),
    ] {
        let package = corpus().read(name).unwrap();
        let mut said = std::collections::BTreeSet::new();
        for language in UiLanguage::ALL {
            let why = check_template(&package, PANEL_SIZE).unwrap_err();
            let message = TemplateRefusal::of(&nowhere, Some(name), why)
                .reason(language)
                .message;
            for named in ["`cpu`", field] {
                assert!(message.contains(named), "{language:?}: {message}");
            }
            // A sentence, and not a word put there meanwhile.
            assert!(message.chars().count() > 18, "{language:?}: {message}");
            assert!(
                said.insert(message.clone()),
                "{language:?} repeats {message}"
            );
        }
    }
}
