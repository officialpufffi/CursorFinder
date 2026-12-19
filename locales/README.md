# Adding a language

Copy `en.json` to a new JSON file in this folder, such as `fr.json`. Translate its values and change `_meta`:

```json
"_meta": {
  "locale": "fr",
  "name": "Français",
  "flag": "fr"
}
```

Keep the existing message keys and placeholders such as `{0}`, `{version}`, and `{error}`. Placeholders may move within the translated sentence. Language names are displayed in their own language.

Every JSON file here is discovered automatically when building. No Rust registration is needed. Missing translations fall back to English; mismatched placeholders stop the build with an error.

Flag images are optional. `"flag": "fr"` selects `assets/flags/fr.png`; if absent, the picker shows a globe. Existing flags can be reused. All language files and available PNG flags are embedded in the executable.

The first choice is always System language. It follows the Windows display locale where supported, otherwise English. Explicit choices are saved in settings and apply immediately.
