export type ToastKind = 'success' | 'error' | 'info' | 'warning';

export interface Toast {
  id: number;
  kind: ToastKind;
  title: string;
  message?: string;
  details?: string;
  actionLabel?: string;
  action?: () => void;
}

class ToastStore {
  items = $state<Toast[]>([]);
  private nextId = 1;
  private timers = new Map<number, ReturnType<typeof setTimeout>>();

  private push(kind: ToastKind, title: string, opts: Partial<Toast> = {}): number {
    const id = this.nextId++;
    const toast: Toast = { id, kind, title, ...opts };
    // Keep at most 4 toasts; drop the oldest.
    if (this.items.length >= 4) {
      const oldest = this.items[0];
      this.dismiss(oldest.id);
    }
    this.items = [...this.items, toast];
    const ttl = kind === 'error' ? 9000 : kind === 'warning' ? 7000 : 4200;
    this.timers.set(
      id,
      setTimeout(() => this.dismiss(id), ttl)
    );
    return id;
  }

  success(title: string, message?: string) {
    return this.push('success', title, { message });
  }

  info(title: string, message?: string) {
    return this.push('info', title, { message });
  }

  warning(title: string, message?: string) {
    return this.push('warning', title, { message });
  }

  error(title: string, message?: string, details?: string) {
    return this.push('error', title, { message, details });
  }

  dismiss(id: number) {
    const timer = this.timers.get(id);
    if (timer) clearTimeout(timer);
    this.timers.delete(id);
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toasts = new ToastStore();
