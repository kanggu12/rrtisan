// Keeps a fault in one part of the page from taking the rest of it away, and the map with it.
import { RotateCcw } from "lucide-react";
import { Component, type ReactNode } from "react";
import { t } from "../words/words";

// `page`: what it stands around has the whole window, so its place is the middle of it, below the header.
export class Safe extends Component<{ children: ReactNode; page?: boolean }, { why: string | null }> {
  override state = { why: null as string | null };
  static getDerivedStateFromError(e: unknown) {
    return { why: e instanceof Error ? e.message : String(e) };
  }
  override render() {
    if (this.state.why === null) return this.props.children;
    const fault = (
      <section className="pane pointer-events-auto m-auto max-w-96" role="alert">
        <div className="pane-body !py-4 grid gap-3">
          <p className="font-semibold">{t("This part of the page could not be drawn.")}</p>
          <p className="mono text-xs text-ink-3">{this.state.why}</p>
          <button type="button" className="btn" onClick={() => this.setState({ why: null })}>
            <RotateCcw /> {t("Try again")}
          </button>
        </div>
      </section>
    );
    return this.props.page ? <div className="pointer-events-none fixed inset-x-3 top-[var(--top)] bottom-3 flex">{fault}</div> : fault;
  }
}
