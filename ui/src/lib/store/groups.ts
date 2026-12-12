import { createMemo, createSignal, type Accessor } from "solid-js";
import type { Category } from "../../bindings/Category";
import type { CompletionSettings } from "../../bindings/CompletionSettings";
import type { Game } from "../../bindings/Game";
import type { GroupBy } from "../../bindings/GroupBy";
import type { GroupMerge } from "../../bindings/GroupMerge";
import type { ProviderInfo } from "../../bindings/ProviderInfo";
import type { ViewUiState } from "../../bindings/ViewUiState";
import * as api from "../api";
import { errorMessage } from "../errors";
import { groupGames } from "../grouping";
import { mergeSources } from "../query";
import { collapsedKeys, toggleCollapsed } from "../viewUi";

export interface GroupsDeps {
  games: Accessor<Game[]>;
  providers: Accessor<ProviderInfo[]>;
  categories: Accessor<Category[]>;
  completion: Accessor<CompletionSettings>;
  seenSources: Accessor<ReadonlySet<string>>;
  activeViewId: Accessor<string | null>;
  /** What the open view remembers (collapsed groups, the picked group). */
  activeUi: Accessor<ViewUiState>;
  updateUi: (id: string | null, change: (state: ViewUiState) => ViewUiState) => void;
  groupBy: Accessor<GroupBy>;
  groupList: Accessor<boolean>;
}

/** The open view's groups: combining, the group list, collapsing and jumping to a group. */
export function createGroups(deps: GroupsDeps) {
  const {
    games,
    providers,
    categories,
    completion,
    seenSources,
    activeViewId,
    activeUi,
    updateUi,
    groupBy,
    groupList,
  } = deps;
  /** A request to scroll the open grid or list to a group (`seq` makes repeats distinct). */
  const [groupJump, setGroupJump] = createSignal<{ key: string; seq: number } | null>(null);
  let jumpSeq = 0;
  /** Combined groups per grouping field (settings). */
  const [groupMerges, setGroupMergesState] = createSignal<Partial<Record<string, GroupMerge[]>>>(
    {},
  );

  const sources = createMemo(() => mergeSources(providers(), seenSources()));
  const groupContext = () => {
    const names = new Map(sources().map((s) => [s.id, s.name]));
    return {
      categories: categories(),
      sourceName: (id: string) => names.get(id) ?? id,
      storeOrder: providers().map((p) => p.id),
      statuses: completion().statuses,
    };
  };
  /** The combined groups of the open view's grouping field. */
  const activeMerges = () => groupMerges()[groupBy()] ?? [];
  /** Every group of the open view (the group list shows them all). */
  const allGroups = createMemo(() =>
    groupGames(games(), groupBy(), { ...groupContext(), merges: activeMerges() }),
  );
  /** The open view's groups as they are without combining (to pick what to combine). */
  const plainGroups = createMemo(() => groupGames(games(), groupBy(), groupContext()));
  /** The open view's (or the given games') groups by any field, without combining. */
  const plainGroupsBy = (field: GroupBy, of?: Game[]) =>
    of === undefined && field === groupBy()
      ? plainGroups()
      : groupGames(of ?? games(), field, groupContext());
  /** The group picked in the group list, while it still exists; null: all groups. */
  const pickedGroup = createMemo<string | null>(() => {
    if (!groupList()) return null;
    const key = activeUi().pickedGroup[groupBy()];
    return key !== undefined && allGroups().some((g) => g.key === key) ? key : null;
  });
  /** The groups the games show in: only the picked one, else all. */
  const groups = createMemo(() => {
    const picked = pickedGroup();
    return picked === null ? allGroups() : allGroups().filter((g) => g.key === picked);
  });
  /** Group headers show while grouped, unless a single group is picked. */
  const showGroupHeaders = () => groupBy() !== "none" && pickedGroup() === null;
  const collapsedGroups = createMemo<ReadonlySet<string>>(
    () => new Set(collapsedKeys(activeUi(), groupBy())),
  );

  /**
   * Replaces the combined groups of one grouping field; every view grouped by it follows.
   * Resolves to an error message, or null.
   */
  async function saveGroupMerges(field: GroupBy, merges: GroupMerge[]): Promise<string | null> {
    try {
      setGroupMergesState(await api.setGroupMerges(field, merges));
      return null;
    } catch (error) {
      return errorMessage(error);
    }
  }

  function toggleGroup(key: string) {
    updateUi(activeViewId(), (state) => toggleCollapsed(state, groupBy(), key));
  }

  /** Shows only one group of the group list; null shows all of them (remembered per view). */
  function pickGroup(key: string | null) {
    const field = groupBy();
    updateUi(activeViewId(), (state) => {
      const { [field]: _old, ...rest } = state.pickedGroup;
      return { ...state, pickedGroup: key === null ? rest : { ...rest, [field]: key } };
    });
  }

  /** Expands a group if needed and asks the open grid or list to scroll to it; with the group
   *  list, picks it there. */
  function jumpToGroup(key: string) {
    if (groupList()) {
      pickGroup(key);
      return;
    }
    if (collapsedGroups().has(key)) toggleGroup(key);
    setGroupJump({ key, seq: ++jumpSeq });
  }

  /** Collapses (or expands) every group of the open view's grouping. */
  function setAllGroupsCollapsed(collapse: boolean) {
    const keys = collapse ? groups().map((g) => g.key) : [];
    updateUi(activeViewId(), (state) => ({
      ...state,
      collapsed: { ...state.collapsed, [groupBy()]: keys },
    }));
  }

  return {
    setGroupJump,
    setGroupMergesState,
    sources,
    /** The members `store` hands out. */
    expose: {
      sources,
      activeMerges,
      plainGroups,
      plainGroupsBy,
      allGroups,
      groupMerges,
      saveGroupMerges,
      pickedGroup,
      pickGroup,
      showGroupHeaders,
      groups,
      collapsedGroups,
      groupJump,
      jumpToGroup,
      setAllGroupsCollapsed,
      toggleGroup,
    },
  };
}
