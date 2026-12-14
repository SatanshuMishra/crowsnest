import type {
  ChartSheet,
  LabelRequest,
  MapPickerRequest,
  RadialRequest,
  ShipPickerRequest,
} from "./ui-types";

class ChartOverlays {
  radial = $state.raw<RadialRequest | null>(null);
  shipPicker = $state.raw<ShipPickerRequest | null>(null);
  mapPicker = $state.raw<MapPickerRequest | null>(null);
  label = $state.raw<LabelRequest | null>(null);
  sheet = $state<ChartSheet | null>(null);
  exportPlanIds = $state.raw<readonly string[]>([]);

  get anyOpen(): boolean {
    return (
      this.radial !== null ||
      this.shipPicker !== null ||
      this.mapPicker !== null ||
      this.label !== null ||
      this.sheet !== null
    );
  }

  openRadial(request: RadialRequest): void {
    this.radial = request;
  }

  closeRadial(): void {
    const closing = this.radial;
    this.radial = null;
    closing?.onClose?.();
  }

  openShipPicker(request: ShipPickerRequest): void {
    this.shipPicker = request;
  }

  openMapPicker(request: MapPickerRequest): void {
    this.mapPicker = request;
  }

  editLabel(request: LabelRequest): void {
    this.label = request;
  }

  openSheet(sheet: ChartSheet): void {
    this.exportPlanIds = [];
    this.sheet = sheet;
  }

  exportPlans(planIds: readonly string[]): void {
    this.exportPlanIds = planIds;
    this.sheet = "share";
  }

  closeAll(): void {
    this.closeRadial();
    this.shipPicker = null;
    this.mapPicker = null;
    this.label = null;
    this.sheet = null;
  }
}

export const overlays = new ChartOverlays();
