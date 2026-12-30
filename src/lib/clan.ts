import { averageOf, type Sample } from "./team";
import { sortedBy, type SortKey } from "./sort";
import type { ClanMember, ClanRatings, ClanReport, ClanRole, ColumnSort, Region, StatLine, TeamAverage } from "./types";

export interface ClanRef {
  id: number;
  tag: string;
  region: Region;
}

const ROLES: Record<ClanRole, { name: string; rank: number }> = {
  commander: { name: "Commander", rank: 0 },
  executiveOfficer: { name: "Deputy commander", rank: 1 },
  recruitmentOfficer: { name: "Recruiter", rank: 2 },
  commissionedOfficer: { name: "Commissioned officer", rank: 3 },
  officer: { name: "Line officer", rank: 4 },
  private: { name: "Midshipman", rank: 5 },
};

export function roleName(role: ClanRole): string {
  return ROLES[role].name;
}

export type ClanColumn =
  | "name"
  | "role"
  | "battles"
  | "winRate"
  | "personalRating"
  | "avgDamage"
  | "avgFrags"
  | "avgXp"
  | "lastBattle";

function memberKeys(member: ClanMember, column: ClanColumn): readonly SortKey[] | null {
  switch (column) {
    case "name":
      return [member.name];
    case "role":
      return [ROLES[member.role].rank, member.name];
    case "lastBattle":
      return member.lastBattleAt === null ? null : [member.lastBattleAt];
    default: {
      const value = member.overall?.[column] ?? null;
      return value === null || !hasBattles(member) ? null : [value];
    }
  }
}

export function sortMembers(members: readonly ClanMember[], sort: ColumnSort | null): ClanMember[] {
  const ranked = sortedBy(members, (member) => memberKeys(member, "role"), false);
  return sort === null ? ranked : sortedBy(ranked, (member) => memberKeys(member, sort.column as ClanColumn), sort.descending);
}

export function withRatings(report: ClanReport, update: ClanRatings): ClanReport {
  if (update.clanId !== report.id) {
    return report;
  }
  return {
    ...report,
    members: report.members.map((member) => {
      const rating = update.ratings[String(member.accountId)];
      if (rating === undefined) {
        return member;
      }
      return {
        ...member,
        overall: member.overall ? { ...member.overall, personalRating: rating } : null,
        ratingState: rating === null ? "unavailable" : "ready",
      };
    }),
  };
}

type AveragedKind = "battles" | "winRate" | "personalRating" | "avgDamage" | "avgFrags" | "avgXp";

export interface ClanSummary {
  averages: Record<AveragedKind, number | null>;
  withStats: number;
  rated: number;
  total: number;
}

function samples(lines: readonly StatLine[], kind: AveragedKind): Sample[] {
  return lines.flatMap((line) => {
    const value = line[kind];
    return value === null ? [] : [{ value, battles: line.battles }];
  });
}

export function hasBattles(member: ClanMember): boolean {
  return member.overall !== null && member.overall.battles > 0;
}

export function summarizeClan(members: readonly ClanMember[], method: TeamAverage): ClanSummary {
  const lines = members.filter(hasBattles).flatMap((member) => member.overall ?? []);
  const average = (kind: AveragedKind) => averageOf(samples(lines, kind), method);
  return {
    averages: {
      battles: averageOf(samples(lines, "battles"), method === "weighted" ? "mean" : method),
      winRate: average("winRate"),
      personalRating: average("personalRating"),
      avgDamage: average("avgDamage"),
      avgFrags: average("avgFrags"),
      avgXp: average("avgXp"),
    },
    withStats: lines.length,
    rated: members.filter((member) => hasBattles(member) && member.ratingState !== "pending").length,
    total: members.length,
  };
}

const DAY_SECONDS = 86_400;
const DAYS_LISTED = 61;
const DAYS_IN_MONTH = 30.4;
const DAYS_IN_YEAR = 365;

export function daysAgo(seconds: number | null, now: number): string | null {
  if (seconds === null) {
    return null;
  }
  const days = Math.max(0, Math.floor((now - seconds) / DAY_SECONDS));
  if (days < 1) {
    return "Today";
  }
  if (days < DAYS_LISTED) {
    return `${days} d ago`;
  }
  const months = Math.floor(days / DAYS_IN_MONTH);
  return months < 24 ? `${months} mo ago` : `${Math.floor(days / DAYS_IN_YEAR)} y ago`;
}

const DATES = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });

export function dateLabel(seconds: number): string {
  return DATES.format(new Date(seconds * 1000));
}
