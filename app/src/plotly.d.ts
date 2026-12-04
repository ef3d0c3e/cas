// Our own types for the few Plotly.js calls the app makes (CAS-DOC-62 §13), in
// place of an @types/plotly.js dependency. Data, layout and config are figure.ts's
// plain objects; Plotly reads them as JSON.

declare module "plotly.js-gl3d-dist-min" {
  export type PlotData = Record<string, unknown>;
  export type PlotLayout = Record<string, unknown>;
  export type PlotConfig = Record<string, unknown>;

  /** A div Plotly has drawn into. */
  export interface PlotlyHTMLElement extends HTMLDivElement {
    /** Plotly's event hook, e.g. `plotly_relayout`, `plotly_afterplot`. */
    on(event: string, handler: (event: unknown) => void): void;
  }

  export interface PlotlyStatic {
    newPlot(root: HTMLElement, data: PlotData[], layout?: PlotLayout, config?: PlotConfig): Promise<PlotlyHTMLElement>;
    react(root: HTMLElement, data: PlotData[], layout?: PlotLayout, config?: PlotConfig): Promise<PlotlyHTMLElement>;
    relayout(root: HTMLElement, update: PlotLayout): Promise<PlotlyHTMLElement>;
    /** `update`'s keys hold one value per trace in `traces`. */
    restyle(root: HTMLElement, update: Record<string, unknown[]>, traces: number[]): Promise<PlotlyHTMLElement>;
    purge(root: HTMLElement): void;
    /** A data URL of the figure. */
    toImage(
      root: HTMLElement,
      options: { format: "png" | "svg" | "jpeg" | "webp"; width?: number; height?: number },
    ): Promise<string>;
  }

  const Plotly: PlotlyStatic;
  export default Plotly;
}
