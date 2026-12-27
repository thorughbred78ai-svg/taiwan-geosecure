#!/usr/bin/env python3
"""Classify HHHuang public MIT repos into six application modules.
Local-only: queries gh for public repos, writes catalog/modules.json,
docs/MODULES.md and README navigation in taiwan-geosecure. No repo deleted.
"""
import json, subprocess, pathlib, sys
ROOT = pathlib.Path.home()/"projects/taiwan-geosecure"
GROUPS = [
 ("foundation","GeoSecure 基礎","GeoSecure Foundation"),
 ("water","水資源","Water Resources"),
 ("disaster","防災","Disaster Prevention"),
 ("transport","交通","Transport"),
 ("livelihood","民生","Livelihood"),
 ("public-works","公共工程","Public Works"),
]
MAP = {}
def add(g, names):
    for n in names.split(): MAP[n]=g
add("foundation","taiwan-geosecure taiwan-gis-ai taiwan-gov-data-mcp taiwan-rust-service-template meeting-survey pdf-reviewer omarchy-health-watch taiwan-open-dashboard")
add("water","river-smart-platform stormwater-design taiwan-1d-hydraulics taiwan-groundwater taiwan-idf taiwan-outflow-check taiwan-water-data taiwan-water-hub taiwan-water-level-alert taiwan-water-open-series taiwan-water-quality taiwan-water-use taoyuan-rain-survey taoyuan-water-monitor taoyuan-water-service water-ai-iso water-law-prompt water-reclamation-platform")
add("disaster","pumpsquad tainan-impact taiwan-disaster-dispatch taiwan-flood-impact taiwan-hillside-conservation taiwan-seismic-design taoyuan-impact")
add("transport","taiwan-bike-info taiwan-bus-info taiwan-parking-ev taiwan-road-safety taiwan-tdx-status")
add("livelihood","TWSE-OpenAPI taiwan-air-quality taiwan-childcare taiwan-dengue-heat taiwan-living-prices taiwan-longterm-care taiwan-rent-burden taiwan-utility-outage")
add("public-works","Sewage-Channel-Blockage-Prediction-Platform construction-log storm-sewer-analyzer taiwan-construction-network taiwan-procurement-radar taiwan-public-works-doc-check taiwan-public-works-map taiwan-qc-platform taoyuan-inspection-termux taiwan-valuation-payment taiwan-sewer-connection")
EXCLUDE_PREFIX=("awesome-",)
EXCLUDE={"thorughbred78ai-svg.github.io"}
out=subprocess.check_output(["gh","repo","list","thorughbred78ai-svg","--limit","200","--json","name,visibility,description,url"],text=True)
repos=[r for r in json.loads(out) if r["visibility"]=="PUBLIC" and r["name"] not in EXCLUDE and not r["name"].startswith(EXCLUDE_PREFIX)]
unmapped=[r["name"] for r in repos if r["name"] not in MAP]
if unmapped:
    print("UNMAPPED",unmapped); sys.exit(1)
modules=[]
for gid,zh,en in GROUPS:
    items=sorted([r for r in repos if MAP[r["name"]]==gid],key=lambda r:r["name"].lower())
    modules.append({"id":gid,"name_zh":zh,"name_en":en,"count":len(items),
      "repos":[{"name":r["name"],"url":r["url"],"description":r.get("description") or ""} for r in items]})
data={"schema":"taiwan-geosecure-modules/1.0","creator":"HHHuang","license":"MIT",
 "note_zh":"六大應用模組分類；不刪除任何 repo，各專案維持獨立 Release，共用 GeoSecure OGC/GeoTrust/Security Gateway 降低維護成本。",
 "note_en":"Six application modules; no repository is deleted. Each project keeps independent releases while sharing GeoSecure OGC/GeoTrust/Security Gateway to cut maintenance cost.",
 "total":len(repos),"modules":modules}
(ROOT/"catalog").mkdir(exist_ok=True)
(ROOT/"catalog/modules.json").write_text(json.dumps(data,ensure_ascii=False,indent=2)+"\n")
lines=["# 六大應用模組 / Six Application Modules","",
 f"共 {len(repos)} 個公開 MIT 專案，分類登錄於 GeoCatalog（`catalog/modules.json`，啟動時種子載入）。不刪除任何 repo；各專案維持獨立 Release，共用 GeoSecure OGC / GeoTrust / Security Gateway。","",
 f"{len(repos)} public MIT projects registered in GeoCatalog (`catalog/modules.json`, seeded at startup). No repository is deleted; each keeps independent releases while sharing GeoSecure OGC / GeoTrust / Security Gateway.",""]
for m in modules:
    lines += [f"## {m['name_zh']} / {m['name_en']} ({m['count']})",""]
    for r in m["repos"]:
        lines.append(f"- [{r['name']}]({r['url']})")
    lines.append("")
(ROOT/"docs/MODULES.md").write_text("\n".join(lines))
# README navigation between markers
readme=ROOT/"README.md"; text=readme.read_text()
nav=["<!-- MODULES:START -->","## 六大應用模組導覽 / Six-Module Navigation",""]
for m in modules:
    nav.append(f"- **{m['name_zh']} / {m['name_en']}** ({m['count']}): "+" · ".join(f"[{r['name']}]({r['url']})" for r in m["repos"]))
nav += ["","詳見 [docs/MODULES.md](docs/MODULES.md) 與 GeoCatalog `GET /api/catalog/datasets?q=<模組id>`。","<!-- MODULES:END -->"]
block="\n".join(nav)
if "<!-- MODULES:START -->" in text:
    import re; text=re.sub(r"<!-- MODULES:START -->.*?<!-- MODULES:END -->",block,text,flags=re.S)
else:
    text=text.rstrip()+"\n\n"+block+"\n"
readme.write_text(text)
print(json.dumps({"total":len(repos),"counts":{m["id"]:m["count"] for m in modules}},ensure_ascii=False))
