import * as React from "react";
import { useDraggable } from "@dnd-kit/core";
import { Repeat, TriangleAlert } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Calendar } from "@/components/ui/calendar";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ShortcutKeys } from "@/components/ui/kbd";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { TagLabel } from "@/components/TagLabel";
import { describeCron } from "@/lib/repeat";
import { parseTagParts } from "@/lib/tags";
import { textFilterHasTerm } from "@/lib/taskFilter";
import type { RescheduleMode, Task, TaskMotion, TaskStatus } from "@/lib/types";
import {
  formatDue,
  isOverdue,
  matchesDueQuickPreset,
  toDatetimeLocalValue,
  type DueQuickPreset,
} from "@/lib/time";
import { cn } from "@/lib/utils";

/** Keep time-of-day from `current` datetime-local value; set calendar day from `day`. */
function withLocalDate(current: string, day: Date): string {
  const existing = new Date(current);
  const hours = Number.isNaN(existing.getTime()) ? 16 : existing.getHours();
  const minutes = Number.isNaN(existing.getTime()) ? 0 : existing.getMinutes();
  const next = new Date(day);
  next.setHours(hours, minutes, 0, 0);
  return toDatetimeLocalValue(next);
}

function parseDatetimeLocal(value: string): Date | undefined {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? undefined : date;
}

const STATUS_ORDER: TaskStatus[] = ["inactive", "active", "complete"];

const STATUS_LABEL: Record<TaskStatus, string> = {
  inactive: "Inactive",
  active: "Active",
  complete: "Complete",
};

const RESCHEDULE_PRESETS: { mode: DueQuickPreset; label: string }[] = [
  { mode: "today", label: "Today" },
  { mode: "tomorrow", label: "Tomorrow" },
  { mode: "next_monday", label: "Next Monday" },
  { mode: "first_monday_next_month", label: "First Monday of Next Month" },
];

function taskDescriptionText(description: string | null): string | null {
  const text = description?.trim() ?? "";
  if (text.length === 0) return null;
  return text;
}

function nextStatus(status: TaskStatus): TaskStatus | null {
  const index = STATUS_ORDER.indexOf(status);
  if (index < 0 || index >= STATUS_ORDER.length - 1) return null;
  return STATUS_ORDER[index + 1] ?? null;
}

/** Shared next status when every target has the same status; otherwise null. */
function sharedNextStatus(tasks: Task[]): TaskStatus | null {
  if (tasks.length === 0) return null;
  const first = tasks[0]!.status;
  if (!tasks.every((t) => t.status === first)) return null;
  return nextStatus(first);
}

export type ReschedulePreset = Exclude<RescheduleMode, "custom">;

type TaskCardProps = {
  task: Task;
  now: Date;
  /** Current board text filter — used to highlight active tag terms. */
  textQuery?: string;
  selected: boolean;
  /** True while this card is part of the active multi/single drag. */
  dragging: boolean;
  /** Live-sync enter / exit / flash motion. */
  motion?: TaskMotion | undefined;
  selectedTasks: Task[];
  onToggleSelect: (id: string) => void;
  onSelectExclusive: (id: string) => void;
  onPrepareContextSelection: (id: string) => void;
  /** Toggle this tag name in the board text filter (OR terms). */
  onFilterTag?: (tagName: string) => void;
  onEdit: (task: Task) => void;
  onUpdateStatus: (ids: string[], status: TaskStatus) => void;
  onReschedule: (ids: string[], mode: ReschedulePreset) => void;
  onRescheduleCustom: (ids: string[], dueAt: string) => void;
  onDelete: (ids: string[]) => void;
};

const DRAG_STACK_LIMIT = 3;

/** Floating preview shown under the pointer while dragging one or more tasks. */
export function TaskDragPreview({
  tasks,
  now,
}: {
  tasks: Task[];
  now: Date;
}): React.JSX.Element | null {
  if (tasks.length === 0) return null;

  const visible = tasks.slice(0, DRAG_STACK_LIMIT);
  const extra = tasks.length - visible.length;

  return (
    <div className="relative w-[min(100vw-2rem,18rem)]">
      {/* Back-to-front so the grabbed card sits on top of the stack. */}
      {[...visible].reverse().map((task, reverseIndex) => {
        const index = visible.length - 1 - reverseIndex;
        const overdue = task.status !== "complete" && isOverdue(task.due_at, now);
        const description = taskDescriptionText(task.description);
        const isFront = index === 0;
        return (
          <div
            key={task.id}
            className={cn(
              "rounded-md border border-primary/40 bg-card px-3 py-2.5 shadow-xl",
              !isFront && "pointer-events-none absolute inset-x-0 top-0",
            )}
            style={
              isFront
                ? { position: "relative", zIndex: visible.length }
                : {
                    transform: `translate(${index * 6}px, ${index * 6}px)`,
                    zIndex: visible.length - index,
                    opacity: Math.max(0.55, 1 - index * 0.15),
                  }
            }
          >
            {isFront ? (
              <>
                <div className="flex items-start justify-between gap-2">
                  <p className="text-sm font-medium leading-snug">{task.title}</p>
                  {tasks.length > 1 ? (
                    <span className="shrink-0 rounded-md bg-primary px-1.5 py-0.5 text-[10px] font-semibold text-primary-foreground tabular-nums">
                      {tasks.length}
                    </span>
                  ) : null}
                </div>
                {description ? (
                  <p className="mt-0.5 text-xs font-normal leading-snug whitespace-pre-wrap break-words text-muted-foreground">
                    {description}
                  </p>
                ) : null}
                <p
                  className={cn(
                    "mt-1 flex items-center gap-1 text-xs",
                    overdue ? "font-medium text-red-400" : "text-muted-foreground",
                  )}
                >
                  {overdue ? (
                    <TriangleAlert className="size-3.5 shrink-0" aria-hidden />
                  ) : null}
                  <span>{formatDue(task.due_at, now)}</span>
                </p>
                {extra > 0 ? (
                  <p className="mt-1 text-[10px] text-muted-foreground">
                    +{extra} more
                  </p>
                ) : null}
              </>
            ) : (
              <p className="truncate text-sm font-medium text-muted-foreground">
                {task.title}
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}

export function TaskCard({
  task,
  now,
  textQuery = "",
  selected,
  dragging,
  motion,
  selectedTasks,
  onToggleSelect,
  onSelectExclusive,
  onPrepareContextSelection,
  onFilterTag,
  onEdit,
  onUpdateStatus,
  onReschedule,
  onRescheduleCustom,
  onDelete,
}: TaskCardProps): React.JSX.Element {
  const { attributes, listeners, setNodeRef } = useDraggable({
    id: task.id,
    data: { status: task.status },
  });
  const [customOpen, setCustomOpen] = React.useState(false);
  const [deleteOpen, setDeleteOpen] = React.useState(false);
  const [idCopied, setIdCopied] = React.useState(false);
  const [menuTargets, setMenuTargets] = React.useState<Task[]>([task]);
  const [customDue, setCustomDue] = React.useState(() =>
    toDatetimeLocalValue(new Date(task.due_at)),
  );
  const [calendarMonth, setCalendarMonth] = React.useState(
    () => new Date(task.due_at),
  );
  const confirmDeleteRef = React.useRef<HTMLButtonElement>(null);
  const copyTimerRef = React.useRef<number | null>(null);
  const selectedCustomDue = parseDatetimeLocal(customDue);

  React.useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    };
  }, []);

  const style: React.CSSProperties = {
    // DragOverlay carries the pointer preview; lane cards stay put as ghosts.
    opacity: dragging ? 0.4 : 1,
  };

  const targetIds = menuTargets.map((t) => t.id);
  const multi = menuTargets.length > 1;
  const moveTo = sharedNextStatus(menuTargets);

  function confirmDelete(): void {
    onDelete(targetIds);
    setDeleteOpen(false);
  }

  async function copyTaskIds(): Promise<void> {
    const text = menuTargets.map((t) => t.id).join("\n");
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.left = "-9999px";
      document.body.appendChild(area);
      area.select();
      document.execCommand("copy");
      document.body.removeChild(area);
    }
    setIdCopied(true);
    if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    copyTimerRef.current = window.setTimeout(() => setIdCopied(false), 2000);
  }

  function saveCustomReschedule(): void {
    const date = new Date(customDue);
    if (Number.isNaN(date.getTime())) return;
    onRescheduleCustom(targetIds, date.toISOString());
    setCustomOpen(false);
  }

  const overdue = task.status !== "complete" && isOverdue(task.due_at, now);
  const repeatLabel = task.repeat_cron ? describeCron(task.repeat_cron) : null;
  const description = taskDescriptionText(task.description);

  return (
    <>
      <ContextMenu
        onOpenChange={(open) => {
          if (!open) return;
          const targets =
            selected && selectedTasks.length > 1 ? selectedTasks : [task];
          setMenuTargets(targets);
          onPrepareContextSelection(task.id);
        }}
      >
        <ContextMenuTrigger asChild>
          <div
            data-flip-id={task.id}
            className={cn(
              "w-full shrink-0 will-change-transform",
              motion === "enter" && "jade-card-enter",
              motion === "exit" && "jade-card-exit",
            )}
          >
            <article
              ref={setNodeRef}
              style={style}
              aria-selected={selected}
              className={cn(
                "relative cursor-grab rounded-md border border-transparent bg-card/70 px-3 py-2.5 transition-colors hover:border-border active:cursor-grabbing",
                selected && "border-primary/50 bg-primary/10 ring-1 ring-primary/35",
                dragging && "shadow-lg ring-1 ring-primary/40",
                motion === "flash" && "jade-card-flash",
              )}
              onClick={(event) => {
                if (event.ctrlKey || event.metaKey) {
                  event.preventDefault();
                  event.stopPropagation();
                  onToggleSelect(task.id);
                  return;
                }
                onSelectExclusive(task.id);
              }}
              onDoubleClick={(event) => {
                event.stopPropagation();
                onEdit(task);
              }}
              {...listeners}
              {...attributes}
              onPointerDown={(event) => {
                if (event.ctrlKey || event.metaKey) {
                  // Keep dnd-kit from starting a drag on modifier-click select.
                  return;
                }
                listeners?.onPointerDown?.(event);
              }}
            >
              {idCopied ? (
                <span
                  role="status"
                  className="pointer-events-none absolute right-2 top-2 rounded bg-primary px-1.5 py-0.5 text-[10px] font-medium text-primary-foreground shadow-sm"
                >
                  {multi ? "IDs copied" : "ID copied"}
                </span>
              ) : null}
              <div className="flex items-start justify-between gap-2">
                <h3 className="text-sm font-medium leading-snug text-foreground">{task.title}</h3>
                {task.repeat_cron ? (
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <span
                        className="mt-0.5 shrink-0 text-muted-foreground"
                        aria-label={repeatLabel ?? `Repeats: ${task.repeat_cron}`}
                      >
                        <Repeat className="size-3.5" aria-hidden />
                      </span>
                    </TooltipTrigger>
                    <TooltipContent>
                      {repeatLabel ?? task.repeat_cron}
                    </TooltipContent>
                  </Tooltip>
                ) : null}
              </div>
              {description ? (
                <p className="mt-0.5 text-xs font-normal leading-snug whitespace-pre-wrap break-words text-muted-foreground">
                  {description}
                </p>
              ) : null}
              <p
                className={cn(
                  "mt-1 flex items-center gap-1 text-xs",
                  overdue ? "font-medium text-red-400" : "text-muted-foreground",
                )}
              >
                {overdue ? (
                  <TriangleAlert className="size-3.5 shrink-0" aria-hidden />
                ) : null}
                <span>{formatDue(task.due_at, now)}</span>
                {overdue ? <span className="sr-only">Overdue</span> : null}
              </p>
              {task.tags.length > 0 && (
                <div className="mt-2 flex flex-wrap gap-1">
                  {task.tags.map((tag) => {
                    const keyed = parseTagParts(tag.name).kind === "keyed";
                    const active = textFilterHasTerm(textQuery, tag.name);
                    return (
                      <button
                        key={tag.id}
                        type="button"
                        title={
                          active
                            ? `Remove “${tag.name}” from filter`
                            : `Filter by “${tag.name}”`
                        }
                        aria-pressed={active}
                        className={cn(
                          "cursor-pointer rounded text-[10px] transition-colors",
                          keyed ? "py-0 pl-0 pr-1.5" : "px-1.5 py-0.5",
                          active
                            ? "bg-primary/20 text-primary ring-1 ring-primary/40"
                            : "bg-secondary text-secondary-foreground hover:bg-secondary/80",
                        )}
                        onPointerDown={(event) => {
                          // Don't start a card drag from a tag chip.
                          event.stopPropagation();
                        }}
                        onClick={(event) => {
                          event.preventDefault();
                          event.stopPropagation();
                          onFilterTag?.(tag.name);
                        }}
                        onDoubleClick={(event) => {
                          // Prevent card edit when double-clicking a chip.
                          event.preventDefault();
                          event.stopPropagation();
                        }}
                      >
                        <TagLabel
                          name={tag.name}
                          flushKey={keyed}
                          {...(keyed ? { className: "rounded" } : {})}
                        />
                      </button>
                    );
                  })}
                </div>
              )}
            </article>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          {!multi ? (
            <ContextMenuItem onSelect={() => onEdit(task)}>Edit…</ContextMenuItem>
          ) : null}
          <ContextMenuItem onSelect={() => void copyTaskIds()}>
            Copy {multi ? `IDs (${menuTargets.length})` : "ID"}
          </ContextMenuItem>
          {moveTo ? (
            <ContextMenuItem onSelect={() => onUpdateStatus(targetIds, moveTo)}>
              Move to {STATUS_LABEL[moveTo]}
              {multi ? ` (${menuTargets.length})` : ""}
            </ContextMenuItem>
          ) : null}
          <ContextMenuSub>
            <ContextMenuSubTrigger>
              Update status
              {multi ? ` (${menuTargets.length})` : ""}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent>
              {STATUS_ORDER.map((status) => {
                const allHave = menuTargets.every((t) => t.status === status);
                return (
                  <ContextMenuItem
                    key={status}
                    disabled={allHave}
                    onSelect={() => onUpdateStatus(targetIds, status)}
                  >
                    {STATUS_LABEL[status]}
                    {allHave ? " ✓" : ""}
                  </ContextMenuItem>
                );
              })}
            </ContextMenuSubContent>
          </ContextMenuSub>
          <ContextMenuSeparator />
          <ContextMenuSub>
            <ContextMenuSubTrigger>
              Reschedule
              {multi ? ` (${menuTargets.length})` : ""}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent>
              {RESCHEDULE_PRESETS.map(({ mode, label }) => {
                const allMatch = menuTargets.every((t) =>
                  matchesDueQuickPreset(new Date(t.due_at), mode, now),
                );
                return (
                  <ContextMenuItem
                    key={mode}
                    disabled={allMatch}
                    onSelect={() => onReschedule(targetIds, mode)}
                  >
                    {label}
                    {allMatch ? " ✓" : ""}
                  </ContextMenuItem>
                );
              })}
              <ContextMenuItem
                onSelect={() => {
                  const initial = new Date(menuTargets[0]?.due_at ?? task.due_at);
                  setCustomDue(toDatetimeLocalValue(initial));
                  setCalendarMonth(initial);
                  setCustomOpen(true);
                }}
              >
                Custom…
              </ContextMenuItem>
            </ContextMenuSubContent>
          </ContextMenuSub>
          <ContextMenuSeparator />
          <ContextMenuItem
            className="text-destructive focus:bg-destructive/15 focus:text-destructive"
            onSelect={() => setDeleteOpen(true)}
          >
            Delete
            {multi ? ` (${menuTargets.length})` : ""}
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>

      <Dialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <DialogContent
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            confirmDeleteRef.current?.focus();
          }}
        >
          <DialogHeader>
            <DialogTitle>
              {multi ? `Delete ${menuTargets.length} tasks?` : "Delete task?"}
            </DialogTitle>
            <DialogDescription>
              {multi
                ? "The selected tasks will be removed from your board."
                : `“${task.title}” will be removed from your board.`}
            </DialogDescription>
          </DialogHeader>
          <div className="flex justify-end gap-2">
            <Button type="button" variant="ghost" onClick={() => setDeleteOpen(false)}>
              Cancel
            </Button>
            <Button
              ref={confirmDeleteRef}
              type="button"
              variant="destructive"
              onClick={confirmDelete}
            >
              Delete
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={customOpen} onOpenChange={setCustomOpen}>
        <DialogContent
          className="grid-cols-1 gap-3"
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
              event.preventDefault();
              saveCustomReschedule();
            }
          }}
        >
          <DialogHeader className="pr-6">
            <DialogTitle className="flex min-w-0 items-baseline gap-2 text-sm">
              <span className="shrink-0">Reschedule</span>
              <span className="text-muted-foreground" aria-hidden>
                ·
              </span>
              <span className="min-w-0 truncate font-normal text-muted-foreground">
                {multi ? `${menuTargets.length} selected tasks` : task.title}
              </span>
            </DialogTitle>
            <DialogDescription className="sr-only">
              Choose a new due date and time
              {multi ? ` for ${menuTargets.length} selected tasks` : ` for ${task.title}`}.
            </DialogDescription>
          </DialogHeader>
          <Calendar
            mode="single"
            month={calendarMonth}
            onMonthChange={setCalendarMonth}
            selected={selectedCustomDue}
            onSelect={(day) => {
              if (!day) return;
              setCustomDue(withLocalDate(customDue, day));
              setCalendarMonth(day);
            }}
            className="mx-auto rounded-md border border-border bg-transparent p-2"
          />
          <Input
            type="datetime-local"
            value={customDue}
            onChange={(e) => {
              const value = e.target.value;
              setCustomDue(value);
              const parsed = parseDatetimeLocal(value);
              if (parsed) setCalendarMonth(parsed);
            }}
            autoFocus
          />
          <div className="flex justify-end gap-2">
            <Button type="button" variant="ghost" onClick={() => setCustomOpen(false)}>
              Cancel
            </Button>
            <Button type="button" className="gap-2" onClick={saveCustomReschedule}>
              <span>Save</span>
              <ShortcutKeys keys={["Ctrl", "↵"]} className="text-primary-foreground" />
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
