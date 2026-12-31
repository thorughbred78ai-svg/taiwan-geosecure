# Taiwan GeoSecure — 한국어

[繁體中文](README.md) | [English](README.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

> 확장 요약입니다. 전체 사양은 번체 중국어/영어 README가 기준입니다.

![Screenshot](docs/screenshot.png)

## 개요

지리 데이터 신뢰, 카탈로그, 처리, 좌표 변환, 스트리밍, 증거 인프라.

Creator: HHHuang · License: MIT · Rust

## 주요 기능

- GeoTrust SHA-256 manifests and hash chains
- OGC API Features / Records / Processes / Tiles / EDR foundations (not certified)
- Security Gateway, audit chain and edge AI+IoT decisions

## 정적 호스팅 데모

[정적 호스팅 데모](https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure) — 합성 샘플 출력과 스크린샷을 볼 수 있습니다. 백엔드나 실시간 데이터는 연결되어 있지 않습니다.

## 로컬 실행

```sh
git clone https://github.com/thorughbred78ai-svg/taiwan-geosecure
cd taiwan-geosecure
cargo run --release
# http://127.0.0.1:8937
```

## 보안과 제한

- 기본적으로 127.0.0.1에 바인딩합니다. 외부 공개 전 인증, TLS, 권한 검토가 필요합니다.
- 기밀 정보나 개인정보를 입력하지 마세요.
- cannot_judge는 안전하다는 뜻이 아닙니다. 전문가/사람의 최종 판단이 필요합니다.

## 링크

- [Demo guide](docs/DEMO.md)
- [API](docs/API.md)
- [Security](SECURITY.md)
- [Showcase](https://thorughbred78ai-svg.github.io/)
