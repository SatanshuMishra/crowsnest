import { describe, expect, it } from "vitest";
import { ColumnMoves } from "./columnMoves.svelte";

const START = ["ship.battles", "ship.winRate", "ship.damage", "account.battles"];

function builder(start: string[] = START) {
  const saved: string[][] = [];
  const moves = new ColumnMoves(
    () => saved.at(-1) ?? start,
    (columns) => saved.push(columns),
  );
  const [ship, account = ship] = moves.groups;
  const [battles] = ship?.columns ?? [];
  if (!ship || !account || !battles) {
    throw new Error("The starting columns make no groups");
  }
  return { saved, moves, ship, account, battles };
}

const ROW_HEIGHT = 40;

function pointerOn(rows: number) {
  const list = {
    children: { length: rows },
    getBoundingClientRect: () => ({ top: 0, height: rows * ROW_HEIGHT }),
  };
  const handle = { closest: () => list };
  return (row: number, buttons = 1) =>
    ({
      button: 0,
      buttons,
      pointerId: 1,
      clientY: (row + 0.5) * ROW_HEIGHT,
      currentTarget: handle,
      preventDefault: () => undefined,
    }) as unknown as PointerEvent;
}

const idsIn = (moves: ColumnMoves) => moves.groups.flatMap((group) => group.columns.map((column) => column.id));

describe("the move buttons", () => {
  it("keep the last column and say nothing was removed", () => {
    const { moves, battles } = builder(["ship.battles"]);
    moves.remove(battles);
    expect(idsIn(moves)).toEqual(["ship.battles"]);
    expect(moves.announcement).toBe("");
  });

  it("move a column and say where it went", () => {
    const { saved, moves, ship, battles } = builder();
    moves.column(ship, battles, 1);
    expect(saved).toEqual([["ship.winRate", "ship.battles", "ship.damage", "account.battles"]]);
    expect(moves.announcement).toBe("Battles in this ship, position 2 of 3");
  });

  it("move a group and say where it went", () => {
    const { saved, moves, account } = builder();
    moves.group(account, 0);
    expect(saved).toEqual([["account.battles", "ship.battles", "ship.winRate", "ship.damage"]]);
    expect(moves.announcement).toBe("Account, group 1 of 2");
  });

  it("do nothing past either end", () => {
    const { saved, moves, ship, account, battles } = builder();
    moves.column(ship, battles, -1);
    moves.column(ship, battles, 3);
    moves.group(account, 2);
    expect(saved).toEqual([]);
    expect(moves.announcement).toBe("");
  });
});

describe("dragging a column", () => {
  const carried = ["ship.winRate", "ship.damage", "ship.battles", "account.battles"];

  it("shows the new order on the way and saves it once on release", () => {
    const { saved, moves, battles } = builder();
    const over = pointerOn(3);
    moves.lift(over(0), battles);
    moves.carry(over(1));
    moves.carry(over(2));
    expect(idsIn(moves)).toEqual(carried);
    expect(saved).toEqual([]);
    moves.drop(over(2, 0));
    expect(saved).toEqual([carried]);
  });

  it("saves the new order when the release was missed", () => {
    const { saved, moves, battles } = builder();
    const over = pointerOn(3);
    moves.lift(over(0), battles);
    moves.carry(over(2));
    moves.carry(over(0, 0));
    expect(saved).toEqual([carried]);
    expect(moves.lifted).toBeNull();
  });

  it("puts the column back when the drag is cancelled", () => {
    const { saved, moves, battles } = builder();
    const over = pointerOn(3);
    moves.lift(over(0), battles);
    moves.carry(over(2));
    moves.cancel(over(2));
    moves.drop(over(2, 0));
    expect(idsIn(moves)).toEqual(START);
    expect(saved).toEqual([]);
  });
});
