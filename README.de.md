# Taiwan GeoSecure — Deutsch

[繁體中文](README.md) | [English](README.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

> Erweiterte Zusammenfassung. Die README auf traditionellem Chinesisch / Englisch ist die vollständige Referenz.

![Screenshot](docs/screenshot.png)

## Überblick

Geodaten-Vertrauen, Katalog, Verarbeitung, CRS, Streaming und Evidenz-Infrastruktur.

Creator: HHHuang · License: MIT · Rust

## Hauptfunktionen

- GeoTrust SHA-256 manifests and hash chains
- OGC API Features / Records / Processes / Tiles / EDR foundations (not certified)
- Security Gateway, audit chain and edge AI+IoT decisions

## Statische gehostete Demo

[Statische gehostete Demo](https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure) — Synthetische Beispielausgabe und Screenshot ansehen. Kein Backend und keine Live-Daten sind verbunden.

## Lokal ausführen

```sh
git clone https://github.com/thorughbred78ai-svg/taiwan-geosecure
cd taiwan-geosecure
cargo run --release
# http://127.0.0.1:8937
```

## Sicherheit und Grenzen

- Bindet standardmäßig an 127.0.0.1. Vor externer Bereitstellung Authentifizierung, TLS und Rechteprüfung erforderlich.
- Keine vertraulichen oder personenbezogenen Daten eingeben.
- cannot_judge bedeutet nicht sicher. Professionelle / menschliche Endentscheidung ist erforderlich.

## Links

- [Demo guide](docs/DEMO.md)
- [API](docs/API.md)
- [Security](SECURITY.md)
- [Showcase](https://thorughbred78ai-svg.github.io/)
