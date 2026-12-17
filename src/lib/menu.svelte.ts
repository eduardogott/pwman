export interface MenuItem {
  label?: string;
  icon?: string;
  shortcut?: string;
  action?: () => void;
  disabled?: boolean;
  danger?: boolean;
  separator?: boolean;
  checked?: boolean;
}

class ContextMenuState {
  current = $state.raw<{ x: number; y: number; items: MenuItem[] } | null>(null);

  show(e: MouseEvent, items: MenuItem[]) {
    e.preventDefault();
    e.stopPropagation();
    this.current = { x: e.clientX, y: e.clientY, items };
  }

  close() {
    this.current = null;
  }
}

export const contextMenu = new ContextMenuState();
