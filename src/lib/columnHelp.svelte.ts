import type { StatScope } from "./columns";
import type { StatKind } from "./format";

export type HelpTopic = { type: "stat"; kind: StatKind } | { type: "scope"; scope: StatScope };

interface OpenHelp {
  topic: HelpTopic;
  anchor: HTMLElement;
}

const OPEN_MS = 180;
const CLOSE_MS = 120;

function sameTopic(a: HelpTopic, b: HelpTopic): boolean {
  return a.type === "stat" ? b.type === "stat" && a.kind === b.kind : b.type === "scope" && a.scope === b.scope;
}

export class ColumnHelpTip {
  readonly id: string;
  open = $state.raw<OpenHelp | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(id: string) {
    this.id = id;
  }

  #soon(milliseconds: number, next: OpenHelp | null): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.open = next;
    }, milliseconds);
  }

  #now(next: OpenHelp | null): void {
    clearTimeout(this.#timer);
    this.open = next;
  }

  stay = (): void => {
    clearTimeout(this.#timer);
  };

  leave = (): void => {
    this.#soon(CLOSE_MS, null);
  };

  clear = (): void => {
    this.#now(null);
  };

  describes(topic: HelpTopic): string | undefined {
    return this.open !== null && sameTopic(this.open.topic, topic) ? this.id : undefined;
  }

  explains(topic: HelpTopic): (node: HTMLElement) => () => void {
    return (node) => {
      const help = { topic, anchor: node };
      const point = () => (this.open === null ? this.#soon(OPEN_MS, help) : this.#now(help));
      const focus = (event: FocusEvent) => {
        if (event.target instanceof Element && event.target.matches(":focus-visible")) {
          this.#now(help);
        }
      };
      node.addEventListener("mouseenter", point);
      node.addEventListener("mouseleave", this.leave);
      node.addEventListener("click", this.clear);
      node.addEventListener("focusin", focus);
      node.addEventListener("focusout", this.leave);
      return () => {
        node.removeEventListener("mouseenter", point);
        node.removeEventListener("mouseleave", this.leave);
        node.removeEventListener("click", this.clear);
        node.removeEventListener("focusin", focus);
        node.removeEventListener("focusout", this.leave);
      };
    };
  }
}
