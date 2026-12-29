pub mod civil;
pub mod construction;
pub mod earthquake;
pub mod economy;
pub mod energy;
pub mod environment;
pub mod flood;
pub mod population;
pub mod public_safety;
pub mod traffic;
pub mod typhoon;
pub mod utilities;
pub mod water;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainId {
    Civil,
    Water,
    Flood,
    Earthquake,
    Typhoon,
    Traffic,
    Construction,
    Population,
    Energy,
    Utilities,
    Environment,
    Economy,
    PublicSafety,
}

#[derive(Debug, Clone, Copy)]
pub struct DomainInfo {
    pub id: DomainId,
    pub code: &'static str,
    pub name_zh: &'static str,
    pub description: &'static str,
}

pub const ALL_DOMAINS: &[DomainInfo] = &[
    DomainInfo {
        id: DomainId::Civil,
        code: "civil",
        name_zh: "民生與生活",
        description: "物價、食品安全、住宅、醫療及民生服務",
    },
    DomainInfo {
        id: DomainId::Water,
        code: "water",
        name_zh: "水資源",
        description: "水庫、供水、地下水、再生水及水質",
    },
    DomainInfo {
        id: DomainId::Flood,
        code: "flood",
        name_zh: "水災與治水",
        description: "豪雨、淹水、河川、滯洪及排水",
    },
    DomainInfo {
        id: DomainId::Earthquake,
        code: "earthquake",
        name_zh: "地震與地質",
        description: "地震、震度、土壤液化及地質災害",
    },
    DomainInfo {
        id: DomainId::Typhoon,
        code: "typhoon",
        name_zh: "颱風與氣象",
        description: "颱風、風雨、侵襲機率及氣象警報",
    },
    DomainInfo {
        id: DomainId::Traffic,
        code: "traffic",
        name_zh: "交通運輸",
        description: "道路事故、交通壅塞及公共運輸",
    },
    DomainInfo {
        id: DomainId::Construction,
        code: "construction",
        name_zh: "公共工程",
        description: "工程進度、施工品質及公共設施安全",
    },
    DomainInfo {
        id: DomainId::Population,
        code: "population",
        name_zh: "人口與社會",
        description: "人口密度、人口暴露及社會脆弱度",
    },
    DomainInfo {
        id: DomainId::Energy,
        code: "energy",
        name_zh: "電力與能源",
        description: "供電、電網、再生能源及能源安全",
    },
    DomainInfo {
        id: DomainId::Utilities,
        code: "utilities",
        name_zh: "公用事業",
        description: "自來水、天然氣、通信及公共設施服務",
    },
    DomainInfo {
        id: DomainId::Environment,
        code: "environment",
        name_zh: "環境與污染",
        description: "空氣、水質、廢棄物及土壤污染",
    },
    DomainInfo {
        id: DomainId::Economy,
        code: "economy",
        name_zh: "經濟與產業",
        description: "供應鏈、農業、能源價格及物資供應",
    },
    DomainInfo {
        id: DomainId::PublicSafety,
        code: "public_safety",
        name_zh: "公共安全",
        description: "火災、重大事故、公共場所安全及災害應變",
    },
];

pub fn find_domain(code: &str) -> Option<&'static DomainInfo> {
    ALL_DOMAINS.iter().find(|domain| domain.code == code)
}

pub fn domain_count() -> usize {
    ALL_DOMAINS.len()
}
