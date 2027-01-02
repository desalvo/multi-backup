# Multi Backup visual assets — ownership and provenance (r021)

The application is transitioning away from externally licensed third-party
photos (Unsplash/imgix) to original, locally rendered project artwork.

- scripts/create-photo-assets.py draws original hero and sidebar scenes with
  Pillow: only gradients, server rack geometry, typography and project branding.
- The Rust GUI renders its new dashboard hero directly with eframe/egui vector
  primitives; no third-party image URLs or watermark sources are needed.
- Generated imagery reads no URLs and is created offline; its banner reads
  exactly "Multi Backup", never "img IX" or "imgix".
- New artwork source/compositions are offered under CC0-1.0 where possible.
  Application source code remains EUPL-1.2.
- Preexisting brochures, screenshots, old binary assets and historical release
  artifacts **must still be audited and regenerated**. A new source generator
  alone does not retroactively change published images. Do not claim any
  third-party photo is public domain solely because it can be downloaded.

To rebuild original images:
    python scripts/create-photo-assets.py

Manual/screenshot build must run the command before packaging. For legacy
installers, do not distribute the former Unsplash-derived files.

## Mobile welcome screen · r669 · 2027-01-02

The server room in `mobile/welcome.jpg` is an original synthetic scene generated for Multi Backup with ImageGen from a text description. No reference photograph, stock library, third-party logo or icon pack was imported. Both apps draw the welcome symbols from local geometric paths. The existing launcher icon is unchanged. The SHA-256 of the bundled JPEG is `91b2ab77fca2f78e6653925eee0d397b4e2259fa0a934b424f709c13b37e2687`. This record concerns the new welcome artwork only.

L’immagine dei server è stata generata da una descrizione testuale per Multi Backup. Non sono state importate foto di repertorio o icone di terzi. I simboli della pagina vengono disegnati con tracciati geometrici locali. L’icona di avvio preesistente rimane invariata. La provenienza documentata riguarda solo la nuova schermata.
