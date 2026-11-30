use std::collections::BTreeSet;

use crate::model::{StatMode, StatSource, Totals};
use crate::wg::client::StatBlocks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Splits {
    pub all: &'static [&'static str],
    pub solo: &'static [&'static str],
    pub div2: &'static [&'static str],
    pub div3: &'static [&'static str],
    pub records_damage: bool,
}

const RANDOM: Splits = Splits {
    all: &["pvp"],
    solo: &["pvp_solo"],
    div2: &["pvp_div2"],
    div3: &["pvp_div3"],
    records_damage: true,
};

const RANKED: Splits = Splits {
    all: &["rank_solo", "rank_div2", "rank_div3"],
    solo: &["rank_solo"],
    div2: &["rank_div2"],
    div3: &["rank_div3"],
    records_damage: true,
};

const COOP: Splits = Splits {
    all: &["pve"],
    solo: &["pve_solo"],
    div2: &["pve_div2"],
    div3: &["pve_div3"],
    records_damage: true,
};

const OPERATIONS: Splits = Splits {
    all: &["oper_solo", "oper_div", "oper_div_hard"],
    solo: &["oper_solo"],
    div2: &[],
    div3: &[],
    records_damage: false,
};

const CLAN: Splits = Splits {
    all: &["clan"],
    solo: &[],
    div2: &[],
    div3: &[],
    records_damage: true,
};

pub fn splits(mode: StatMode) -> Splits {
    match mode {
        StatMode::Random => RANDOM,
        StatMode::Ranked => RANKED,
        StatMode::Coop => COOP,
        StatMode::Operations => OPERATIONS,
        StatMode::Clan => CLAN,
    }
}

impl Splits {
    pub fn blocks(self) -> Vec<&'static str> {
        distinct([self.all, self.solo, self.div2, self.div3].concat())
    }
}

fn distinct(names: Vec<&'static str>) -> Vec<&'static str> {
    names
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub fn line(blocks: &StatBlocks, names: &[&str]) -> Option<Totals> {
    names
        .iter()
        .filter_map(|name| blocks.get(*name).copied())
        .reduce(Totals::plus)
}

pub fn account_blocks(planned: Option<StatMode>) -> Vec<&'static str> {
    let fallback = splits(StatMode::Random).blocks();
    let own = planned
        .map(|mode| splits(mode).blocks())
        .unwrap_or_default();
    distinct([fallback, own].concat())
}

pub fn planned_mode(match_group: &str, game_type: &str) -> Option<StatMode> {
    mode_of_match_group(match_group).or_else(|| mode_of_game_type(game_type))
}

fn mode_of_match_group(match_group: &str) -> Option<StatMode> {
    match match_group.trim().to_ascii_lowercase().as_str() {
        "pvp" => Some(StatMode::Random),
        "ranked" => Some(StatMode::Ranked),
        "clan" => Some(StatMode::Clan),
        "cooperative" => Some(StatMode::Coop),
        "pve" | "pve_premade" => Some(StatMode::Operations),
        _ => None,
    }
}

fn mode_of_game_type(game_type: &str) -> Option<StatMode> {
    match game_type.trim().to_ascii_lowercase().as_str() {
        "randombattle" => Some(StatMode::Random),
        "rankedbattle" => Some(StatMode::Ranked),
        "clanbattle" => Some(StatMode::Clan),
        "cooperativebattle" => Some(StatMode::Coop),
        "pvebattle" => Some(StatMode::Operations),
        _ => None,
    }
}

pub fn tentative_source(planned: Option<StatMode>) -> StatSource {
    planned.map_or_else(StatSource::random_instead, StatSource::of)
}

pub fn settled_source<'a>(
    planned: Option<StatMode>,
    visible_accounts: impl IntoIterator<Item = &'a StatBlocks>,
) -> StatSource {
    let Some(mode) = planned else {
        return StatSource::random_instead();
    };
    if mode == StatMode::Random {
        return StatSource::RANDOM;
    }
    let anyone_played_it = visible_accounts
        .into_iter()
        .any(|blocks| line(blocks, splits(mode).all).is_some_and(|totals| totals.battles > 0));
    if anyone_played_it {
        StatSource::of(mode)
    } else {
        StatSource::random_instead()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn played(entries: &[(&str, u64)]) -> StatBlocks {
        entries
            .iter()
            .map(|(name, battles)| {
                (
                    (*name).to_owned(),
                    Totals {
                        battles: *battles,
                        ..Totals::default()
                    },
                )
            })
            .collect()
    }

    #[test]
    fn match_groups_name_the_mode_whose_statistics_apply() {
        assert_eq!(planned_mode("pvp", ""), Some(StatMode::Random));
        assert_eq!(planned_mode("ranked", ""), Some(StatMode::Ranked));
        assert_eq!(planned_mode("clan", ""), Some(StatMode::Clan));
        assert_eq!(planned_mode("cooperative", ""), Some(StatMode::Coop));
        assert_eq!(planned_mode("pve", ""), Some(StatMode::Operations));
        assert_eq!(planned_mode("pve_premade", ""), Some(StatMode::Operations));
        assert_eq!(planned_mode(" PvP ", ""), Some(StatMode::Random));
        for unknown in ["event", "brawl", "training", ""] {
            assert_eq!(planned_mode(unknown, ""), None, "{unknown}");
        }
    }

    #[test]
    fn the_game_type_names_the_mode_when_the_match_group_does_not() {
        assert_eq!(planned_mode("", "RandomBattle"), Some(StatMode::Random));
        assert_eq!(planned_mode("", "RankedBattle"), Some(StatMode::Ranked));
        assert_eq!(planned_mode("", "ClanBattle"), Some(StatMode::Clan));
        assert_eq!(planned_mode("", "CooperativeBattle"), Some(StatMode::Coop));
        assert_eq!(
            planned_mode("pve_hard", "PVEBattle"),
            Some(StatMode::Operations)
        );
        assert_eq!(planned_mode("event", "EventBattle"), None);
        assert_eq!(
            planned_mode("cooperative", "RandomBattle"),
            Some(StatMode::Coop)
        );
    }

    #[test]
    fn operations_count_hard_runs_and_record_no_damage_or_frags() {
        let blocks = played(&[("oper_solo", 10), ("oper_div", 4), ("oper_div_hard", 3)]);
        let operations = splits(StatMode::Operations);
        assert_eq!(
            line(&blocks, operations.all).map(|totals| totals.battles),
            Some(17)
        );
        assert!(!operations.records_damage);
        for mode in [
            StatMode::Random,
            StatMode::Ranked,
            StatMode::Coop,
            StatMode::Clan,
        ] {
            assert!(splits(mode).records_damage, "{mode:?}");
        }
    }

    #[test]
    fn clan_battles_read_their_own_block_with_no_division_splits() {
        let clan = splits(StatMode::Clan);
        assert_eq!(clan.blocks(), vec!["clan"]);
        assert!(clan.solo.is_empty() && clan.div2.is_empty() && clan.div3.is_empty());
    }

    #[test]
    fn a_mode_without_statistics_falls_back_to_random_for_the_whole_match() {
        let players = [played(&[("pvp", 900)]), played(&[("pvp", 40)])];
        assert_eq!(settled_source(None, &players), StatSource::random_instead());
        assert_eq!(tentative_source(None), StatSource::random_instead());
    }

    #[test]
    fn a_mode_nobody_in_the_match_has_played_falls_back_to_random() {
        let players = [played(&[("pvp", 900), ("pve", 0)]), played(&[("pvp", 40)])];
        assert_eq!(
            settled_source(Some(StatMode::Coop), &players),
            StatSource::random_instead()
        );
        assert_eq!(
            settled_source(Some(StatMode::Coop), &[] as &[StatBlocks]),
            StatSource::random_instead()
        );
    }

    #[test]
    fn one_player_with_battles_in_the_mode_keeps_it_for_everyone() {
        let players = [
            played(&[("pvp", 900)]),
            played(&[("pvp", 40), ("rank_div2", 3)]),
        ];
        assert_eq!(
            settled_source(Some(StatMode::Ranked), &players),
            StatSource::of(StatMode::Ranked)
        );
        assert_eq!(
            tentative_source(Some(StatMode::Ranked)),
            StatSource::of(StatMode::Ranked)
        );
    }

    #[test]
    fn a_random_battle_never_reads_as_a_fallback() {
        assert_eq!(
            settled_source(Some(StatMode::Random), &[] as &[StatBlocks]),
            StatSource::RANDOM
        );
    }

    #[test]
    fn a_line_sums_the_blocks_present_and_is_absent_when_none_are() {
        let blocks = played(&[("rank_solo", 10), ("rank_div3", 4)]);
        assert_eq!(
            line(&blocks, splits(StatMode::Ranked).all).map(|totals| totals.battles),
            Some(14)
        );
        assert_eq!(line(&blocks, splits(StatMode::Ranked).div2), None);
        assert_eq!(line(&blocks, &[]), None);
    }

    #[test]
    fn accounts_always_ask_for_random_blocks_beside_the_mode_blocks() {
        assert_eq!(
            account_blocks(None),
            vec!["pvp", "pvp_div2", "pvp_div3", "pvp_solo"]
        );
        assert_eq!(
            account_blocks(Some(StatMode::Coop)),
            vec![
                "pve", "pve_div2", "pve_div3", "pve_solo", "pvp", "pvp_div2", "pvp_div3",
                "pvp_solo"
            ]
        );
    }
}
