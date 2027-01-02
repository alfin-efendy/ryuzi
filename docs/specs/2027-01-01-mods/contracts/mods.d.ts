// What a mod gets from Ryuzi after the first spec of mods.
//
// The names, fields and answers are those of Claude Code 2.1.358 (the types its
// `plugin-authoring` skill writes), so that a mod written for it runs unchanged.
// The words of this file are Ryuzi's. A member that is not here is missing in
// Ryuzi: R11 of ../spec.md says what happens when a mod uses one.
//
// Standard library: ES2023, without DOM and without Node.

declare module 'claude-code' {
  // ---------------------------------------------------------------- the module

  /** A mod exports this. Ryuzi awaits it before the mod counts as loaded. */
  export type Register = (on: On, options: PluginOptions) => unknown

  /** The plugin's `userConfig`: the defaults, then the person's own values. An option with neither is `''`. */
  export type PluginOptions = Readonly<Record<string, string | number | boolean | readonly string[]>>

  /**
   * Adds a hook. Called in `register`, or inside a `session.start` hook while it
   * runs; later it throws. The same function twice on one event throws too.
   * The hooks of one mod nest in the order they are added, the first outermost.
   */
  export type On = {
    <E extends EventName>(event: E, hook: Hook<E>): Registration<E>
    <E extends EventName>(event: E, matcher: Matcher<EventInputs[E]>, hook: Hook<E>): Registration<E>
  }

  export type Registration<E extends EventName = EventName> = {
    /** Answers in place of the hook when it throws, misreturns or overruns. */
    readonly catch: (handler: CatchHandler<E>) => void
  }

  export type Hook<E extends EventName = EventName> = (
    $: EngineInterface,
    e: Readonly<EventInputs[E]>,
    next: Next<E>,
  ) => EventResults[E] | Promise<EventResults[E]>

  /** Returns `undefined` to let the chain go on without this hook. */
  export type CatchHandler<E extends EventName = EventName> = (
    $: EngineInterface,
    e: Readonly<EventInputs[E]>,
    next: Next<E> & Caught,
  ) => EventResults[E] | undefined | Promise<EventResults[E] | undefined>

  /** Runs what is beneath: the hooks that follow, then Ryuzi's own step. */
  export type Next<E extends EventName = EventName> = {
    (e: EventInputs[E]): Promise<EventResults[E]>
    /** Aborted when the hook's time is over or the step beneath is cancelled. */
    readonly signal: AbortSignal
    readonly event: E
    /** Who raised the event: `{ plugin: 'engine', tier: 'core' }` for Ryuzi, tier `user` for a mod. */
    readonly origin: { readonly plugin: string; readonly tier: string }
    readonly budget: { readonly ms: number; readonly remainingMs: number }
  }

  /** `throw` also for an answer with a wrong shape. `budget`: the handler's own time in ms. */
  export type Caught = {
    readonly error: { readonly kind: 'throw' | 'timeout'; readonly message?: string; readonly budget: number }
    /** The failed hook had called `next`. Calling it again gives that result. */
    readonly called: boolean
  }

  /**
   * A partial of `e`. A value is compared with `===`, a RegExp tests the value
   * as text, a list matches when one of its entries does, and an object is a
   * partial of an object. At most 8 levels, 256 values, 64 KiB for one text.
   */
  export type Matcher<I> = { readonly [K in KnownKeys<I>]?: unknown } & { readonly [key: string]: unknown }
  type KnownKeys<I> = I extends unknown ? keyof I : never

  // ---------------------------------------------------------------- the events

  export type EventName = keyof EventInputs

  export type EventInputs = {
    'session.start': SessionStartInput
    'session.end': SessionEndInput
    /** Accepted and never raised: Ryuzi has no client that attaches. */
    'session.attach': { surface: RenderSurface; clientId: string }
    /** Accepted and never raised, as `session.attach`. */
    'session.detach': { surface: RenderSurface; clientId: string; reason: 'detach' | 'end' }
    'prompt.submit': PromptSubmitInput
    'turn.start': TurnStartInput
    'turn.complete': TurnCompleteInput
    'tool.call': ToolCallInput
    'agent.spawn': AgentSpawnInput
    'command.run': CommandRunInput
    'ui.render': RenderInput
    'ui.close': PaneCloseInput
  }

  export type EventResults = {
    'session.start': { cwd: string }
    'session.end': { sessionId: string }
    'session.attach': { clientId: string }
    'session.detach': { clientId: string }
    'prompt.submit': PromptSubmitResult
    'turn.start': { turnId: string }
    'turn.complete': TurnCompleteResult
    'tool.call': ToolCallResult
    'agent.spawn': AgentSpawnResult
    'command.run': CommandRunResult
    'ui.render': RenderNode | null | undefined
    /** Without `next` the pane stays. `deny` is the text that the mod's own close rejects with. */
    'ui.close': { deny?: string } | undefined
  }

  /** Once for each load of a mod. Never at `/clear`. */
  export type SessionStartInput = {
    cwd: string
    /** `terminal` in the shell, `null` in a print run. */
    surface: RenderSurface | null
    isInteractive: boolean
  }

  export type SessionEndInput = {
    /** `unload`: the Session goes on, and this mod alone ends. */
    reason: 'clear' | 'resume' | 'logout' | 'prompt_input_exit' | 'other' | 'unload'
    sessionId: string
    resume: { id: string }
  }

  /** Before the prompt becomes a Turn, and before the UserPromptSubmit commands. */
  export type PromptSubmitInput = {
    text: string
    command?: { name: string; args: string }
    isMeta?: true
    attachments?: readonly { type: 'image' | 'audio' | 'document'; mediaType?: string; filename?: string; id?: string }[]
    context?: readonly string[]
    turnId?: string
    wait: boolean
    origin: PromptOrigin
  }

  export type PromptSubmitResult =
    | { text: string; context?: readonly string[]; origin?: PromptOrigin; drop?: undefined }
    | { drop: string; text?: undefined; context?: undefined; origin?: undefined }

  /** The kinds that Ryuzi gives. */
  export type PromptOrigin =
    | { kind: 'composer' | 'sdk' | 'task-notification' | 'scheduled-trigger' | 'peer' | 'auto-continuation' | 'unclassified' }
    | { kind: 'plugin'; name: string; asUser?: true }

  /** The main conversation's Turn, or an agent's run when `agentId` is there. */
  export type TurnStartInput = { text: string; turnId: string; agentId?: string }

  export type TurnCompleteInput = {
    answer: string
    durationMs: number
    isAborted: boolean
    turnId: string
    agentId?: string
    usage?: TurnUsage
  } & (
    | { reason: 'answer' | 'aborted' | 'error' }
    | { reason: 'refusal'; refusal: { category: string | null; explanation: string | null } }
  )

  /** `text` stands under the answer. */
  export type TurnCompleteResult = { text: string; usage?: TurnUsage }

  export type TurnUsage = {
    input_tokens: number
    output_tokens: number
    cache_read_input_tokens: number
    cache_creation_input_tokens: number
    ephemeral_5m_input_tokens?: number
    ephemeral_1h_input_tokens?: number
    model: string
  }

  /**
   * One tool call, of the main conversation, a sub-agent or a workflow's agent.
   * The tool's input fields stand beside `tool` and `tool_use_id`.
   */
  export type ToolCallInput = {
    tool: string
    tool_use_id: string
    agentId?: string
    requestMeta?: Record<string, string>
    [field: string]: unknown
  }

  export type ToolCallResult =
    | { deny: string; result?: undefined; isError?: undefined; context?: undefined; text?: undefined }
    | {
        /** What the PostToolUse commands get as `tool_response`. */
        result: unknown
        /** What the Model reads, when it is not derived from `result`. */
        text?: string
        /** Added for the Model after the result; the person does not see it. */
        context?: readonly string[]
        isReadOnly?: true
        isError?: undefined
        deny?: undefined
      }
    | { isError: true; result: unknown; text?: string; context?: readonly string[]; isReadOnly?: true; deny?: undefined }

  /** A sub-agent is about to start, a workflow's agent included. */
  export type AgentSpawnInput = {
    tool_use_id: string
    prompt: string
    description: string
    subagentType: string
    provider: { readonly plugin: string; readonly tier: string }
    model?: string
    parentModel: string
    parentAgentId?: string
    permissionMode?: string
    background: boolean
    fork: boolean
    isTeammate?: true
    workflow?: { runId: string; agentIndex: number }
    resume?: { agentId: string }
    name?: string
    cwd?: string
  }

  export type AgentSpawnResult =
    | { model: string; agentId?: string; teammateId?: string; deny?: undefined }
    | { deny: string; model?: undefined; agentId?: undefined; teammateId?: undefined }

  /** A slash command, built-in ones and a mod's own included. */
  export type CommandRunInput = {
    command: string
    args: string
    origin: PromptOrigin
    presentation: { isFullscreen: boolean; columns: number; isColorless?: true }
  }

  /** `text` is the command's output in the transcript. */
  export type CommandRunResult = {
    text?: string
    context?: readonly string[]
    isTextDisplayOnly?: true
    exitCode?: number
  }

  // ------------------------------------------------------------------ drawing

  export type RenderSurface = 'terminal'

  export type RenderInput = {
    surface: RenderSurface
    viewport?: { columns: number; rows: number; isFullscreen?: boolean }
  } & (
    | { component: 'Pane'; requestId: string; plugin: string; props: PaneProps }
    | { component: 'AbovePrompt'; requestId: string; plugin: string; props: AbovePromptProps }
    | { component: 'PromptHint'; requestId: string; plugin?: undefined; props: PromptHintProps }
  )

  /** `requestId` is the id that the pane was opened with. */
  export type PaneProps = {
    title: string
    isFocused: boolean
    isPromptCovered?: true
    bodyColumns: number
    placement: 'dock' | 'inline'
    scroll: SiteScroll
    view: SiteView
  }

  /** The mod's own rows in the band above the prompt. */
  export type AbovePromptProps = {
    /** Always false: Ryuzi draws no survey. */
    hasSurvey: boolean
    isCollapsed: boolean
    isFocused?: boolean
    isWorking: boolean
    maxRows: number
    bodyColumns: number
    scroll: SiteScroll
    view: SiteView
  }

  /** A hook rewrites `hint`, adds `tail`, or returns a tree for the line. */
  export type PromptHintProps = {
    isDraft: boolean
    isShellMode?: true
    isWorking: boolean
    hint: string
    tail?: string
  }

  export type SiteScroll = { offset: number; bodyRows: number }
  export type SiteView = { agentId?: string; isScrolledBack?: boolean }

  export type PaneCloseInput = {
    id: string
    origin: { kind: 'plugin' | 'person' | 'unload' }
    value?: unknown
  }

  export type Elements = {
    Box: ElementConstructor<BoxProps>
    Text: ElementConstructor<TextProps>
    Button: ElementConstructor<ButtonProps>
    Input: ElementConstructor<InputProps>
    Code: ElementConstructor<CodeProps>
    Raster: ElementConstructor<RasterProps>
  }

  /**
   * Box takes any child. Text takes text and Text. Button takes text, Text and
   * Box. Input, Code and Raster take none. Another child makes the tree invalid.
   */
  export type ElementConstructor<P> = (props: P & { children?: RenderChildren }) => RenderElement
  export type RenderElement = { readonly type: string; readonly [field: string]: unknown }
  export type RenderNode = RenderElement | string
  export type RenderChildren = RenderNode | number | boolean | null | undefined | readonly RenderChildren[]

  /** A theme key, `#rrggbb`, `rgb()`, `hsl()`, a colour name or `transparent`. */
  export type Color = string
  /** Cells, or a step. Across: xs 1, sm 1, md 2, lg 3, xl 4. Down: 0, 0, 1, 1, 2. */
  export type Space = number | 'xs' | 'sm' | 'md' | 'lg' | 'xl'

  export type BoxProps = {
    key?: string
    hover?: BoxHoverProps
    position?: 'relative' | 'absolute'
    top?: number
    left?: number
    right?: number
    bottom?: number
    anchor?: 'above'
    flexDirection?: 'row' | 'column' | 'row-reverse' | 'column-reverse'
    flexGrow?: number
    flexShrink?: number
    flexWrap?: 'nowrap' | 'wrap' | 'wrap-reverse'
    alignItems?: 'flex-start' | 'center' | 'flex-end' | 'stretch'
    alignSelf?: 'flex-start' | 'center' | 'flex-end' | 'auto'
    justifyContent?: 'flex-start' | 'center' | 'flex-end' | 'space-between' | 'space-around' | 'space-evenly'
    gap?: Space
    columnGap?: Space
    rowGap?: Space
    width?: number | string
    height?: number | string
    minWidth?: number | string
    minHeight?: number | string
    margin?: Space
    marginX?: Space
    marginY?: Space
    marginTop?: Space
    marginBottom?: Space
    marginLeft?: Space
    marginRight?: Space
    padding?: Space
    paddingX?: Space
    paddingY?: Space
    paddingTop?: Space
    paddingBottom?: Space
    paddingLeft?: Space
    paddingRight?: Space
    /** single, double, round, bold, singleDouble, doubleSingle, classic, arrow, dashed or quote. */
    borderStyle?: string
    borderColor?: Color
    borderDimColor?: boolean
    backgroundColor?: Color
    overflow?: 'visible' | 'hidden'
    /** What does not fit is cut. A terminal does not scroll sideways. */
    overflowX?: 'visible' | 'scroll'
    /** One Box of a pane. */
    overflowY?: 'scroll'
    display?: 'flex' | 'none'
    /** Taken and without effect on a terminal. */
    mono?: boolean
    /** Taken and without effect on a terminal. */
    blur?: number
  }

  /** Applied while the pointer is over the Box, without running a hook. */
  export type BoxHoverProps = {
    scope?: string
    borderStyle?: string
    borderColor?: Color
    borderDimColor?: boolean
    backgroundColor?: Color
    display?: 'flex'
    top?: number
    left?: number
    right?: number
    bottom?: number
  }

  export type TextProps = {
    hover?: TextHoverProps
    color?: Color
    backgroundColor?: Color
    dimColor?: boolean
    bold?: boolean
    italic?: boolean
    underline?: boolean
    strikethrough?: boolean
    inverse?: boolean
    /** `semibold` and `bold` are bold. */
    weight?: 'regular' | 'medium' | 'semibold' | 'bold'
    dir?: 'ltr' | 'rtl'
    wrap?: 'wrap' | 'end' | 'middle' | 'truncate' | 'truncate-start' | 'truncate-middle' | 'truncate-end' | 'clip'
    maxLines?: number
    /** Taken and without effect on a terminal, as `mono` and `tabular`. */
    size?: 'caption' | 'footnote' | 'body' | 'heading' | 'title'
    mono?: boolean
    tabular?: boolean
  }

  export type TextHoverProps = {
    scope?: string
    color?: Color
    backgroundColor?: Color
    dimColor?: boolean
    bold?: boolean
    italic?: boolean
    underline?: boolean
    strikethrough?: boolean
    inverse?: boolean
  }

  export type ButtonProps = {
    /** Default: the label. Ryuzi finds the button again by it after a redraw. */
    key?: string
    label?: string
    /**
     * One digit, lowercase letter or punctuation mark, while its place has the
     * focus. Two buttons of one mod with one hotkey: the later one has it.
     */
    hotkey?: string
    /**
     * A key action of Ryuzi, by name, such as `pane:close`. Its chord presses the
     * button from the prompt. An unknown name makes the tree invalid.
     */
    action?: string
    plain?: true
    dimColor?: boolean
    /** `secondary` is drawn as without it. `plain` wins over `primary`. */
    variant?: 'primary' | 'secondary'
    /** Says that the button closes its place. Without effect on a terminal. */
    role?: 'dismiss'
    /** The focus starts here when the user goes into the place. The first one drawn wins. */
    autoFocus?: true
    hover?: TextHoverProps
    onPress: (e: PressArgument) => void | Promise<unknown>
  }

  export type InputProps = {
    key: string
    label?: string
    placeholder?: string
    value?: string
    /** Default: `submit`. */
    submitLabel?: string
    rows?: number
    autoFocus?: true
    onInput?: (value: string, e: InputArgument) => void
    onSubmit: (value: string, e: InputArgument) => void
  }

  export type PressArgument = {
    plugin: string
    /** The button's key. */
    element: string
    /** `PromptHint`: a click or the button's `action`. The line never takes the keys. */
    component: 'Pane' | 'AbovePrompt' | 'PromptHint'
    requestId: string
    surface: RenderSurface
  }
  export type InputArgument = PressArgument & { kind: 'change' | 'submit'; value: string }

  export type CodeProps = {
    source: string
    language?: string
    path?: string
    startLine?: number
    format?: 'source' | 'diff'
    wrap?: 'wrap' | 'truncate-end'
  }

  /**
   * A picture of cells, row by row. `cells` is padded base64 of `columns * rows`
   * cells, each three little-endian 32-bit numbers: the code point of one
   * printable character one cell wide, the ink and the ground. A colour is
   * `0x00RRGGBB`, or `0x01000000` for the terminal's own.
   */
  export type RasterProps = {
    key: string
    /** 1 to 512. */
    columns: number
    /** 1 to 256. */
    rows: number
    cells: string
  }

  // --------------------------------------------------------------- the calls, $

  export interface EngineInterface {
    /** The mod's own plugin: its name and its folder. */
    plugin: { name: string; root: string }

    ui: {
      /** Draws again what the mod draws. */
      invalidate: (event: 'ui.render') => void
      /** Puts new cells into a Raster that is on the screen, without a hook. */
      blit: (args: { requestId: string; key: string; cells: string; columns?: number; rows?: number }) => Promise<{ deny?: string }>
      resolve: (e: RenderInput) => Readonly<Elements>
      /** A dim line in the transcript, or with `debug` only in the debug log. */
      log: (text: string, options?: { to?: 'transcript' | 'debug' }) => void
      /** One line that goes by itself. `undefined` takes the mod's toast away. */
      toast: (
        text: string | undefined,
        options?: {
          /** Default: 4000. */
          timeoutMs?: number
          /** The line of notices above the prompt instead of the box, without the plugin's name. */
          place?: 'bar'
          /** Taken and without effect on a terminal. */
          position?: 'top' | 'bottom'
          /** With `bar` only, else the call throws. The same key replaces the line where it stands. */
          key?: string
          /** With `bar` only, else the call throws. Default: `medium`. The higher rank is shown first. */
          priority?: 'low' | 'medium'
        },
      ) => void
      /** One line that stays until the mod changes it or takes it away. */
      status: (text: string | undefined) => void
      open: (pane: PaneOpenArgs) => Promise<
        | { isPlaced: true; origin?: PaneCloseInput['origin']; value?: unknown }
        | { isPlaced: false; reason: string }
      >
      /** Closes a pane of the mod. An id that is not open is left alone. `value`: plain data, at most 100,000 characters. */
      close: (pane: { id: string; value?: unknown }) => Promise<void>
    }

    turn: {
      /** Stops the running Turn. Another id than the running one rejects. */
      abort: (input: { turnId: string }) => Promise<void>
    }

    prompt: {
      /**
       * Sends a prompt as the plugin. `wait: false` puts it into the running Turn.
       * Answers when the prompt enters its Turn, and from a hook that a command or
       * a Turn waits for as soon as it is queued.
       */
      submit: (input: {
        text: string
        attachments?: PromptSubmitInput['attachments']
        /** The Model reads the text bare, without the line that names the plugin. */
        asUser?: true
        wait?: boolean
        /** Taken. The Turn runs as it does without it (third spec). */
        consent?: string
      }) => Promise<PromptSubmitResult>
      /**
       * Writes into the prompt box. `refusal`: `no_composer` in a print run,
       * `dialog` while a dialog has the keys. Ryuzi never gives `unanswered`,
       * which the reference gives for an app that does not answer. `text` and
       * `cursor` are the box afterwards.
       */
      fill: (input: {
        text: string
        mode?: 'replace' | 'append' | 'insert'
        cursor?: number
        /** Taken. Ryuzi draws the text without them (third spec). */
        decorations?: unknown[]
      }) => Promise<{ isFilled: boolean; refusal?: 'no_composer' | 'dialog' | 'unanswered'; text: string; cursor: number }>
    }

    command: {
      /** Adds a slash command. Its name again replaces it; a built-in's name is refused. */
      register: (command: CommandSpec) => Promise<{ command: string; dispose: () => Promise<void> }>
    }

    config: {
      /** The rows that `/config` shows. Until Ryuzi has `/config`, the row `theme` alone. */
      list: () => Promise<ConfigRow[]>
    }

    settings: {
      /** The settings in force, or one source's. A source without a file is `{}`. With `key` that key's value, `undefined` when it is not set. */
      read: (args?: { source?: SettingsSource; key?: string }) => Promise<unknown>
    }

    session: {
      /** The release of Claude Code that Ryuzi follows, not Ryuzi's own version. */
      version: () => Promise<{ version: string }>
      /** `['terminal']` in the shell, `[]` in a print run. */
      surfaces: () => Promise<readonly RenderSurface[]>
    }

    env: {
      /** `name` is a literal in the source. */
      get: (name: string) => Promise<string | undefined>
    }

    fs: {
      read: {
        (path: string, options?: { as?: 'text'; offset?: number; length?: number }): Promise<string>
        (path: string, options: { as: 'bytes'; offset?: number; length?: number }): Promise<FsBytes>
      }
      write: {
        (path: string, data: string | FsBytes): Promise<void>
        (path: string, data: string | FsBytes, options: { ifVersion: number }): Promise<{ isSet: boolean; version: number }>
      }
      remove: {
        (path: string): Promise<void>
        (path: string, options: { ifVersion: number }): Promise<{ isDeleted: boolean; version: number }>
      }
      rename: (from: string, to: string) => Promise<void>
      copy: (from: string, to: string) => Promise<void>
      /** Without a path: the Session's working directory. */
      list: (path?: string) => Promise<FsEntry[]>
      exists: (path: string) => Promise<boolean>
      /** With `resolve` also `realPath`. */
      stat: (path: string, options?: { resolve: boolean }) => Promise<FsStat>
      /**
       * The files that exist under `names` (relative `.md` names without `..`) in
       * each folder from the file system's root down, root first. The walk ends at
       * the working directory, or with `of` at the folder of that file. With
       * `below` it reads only the folders strictly inside that one.
       */
      ancestors: (request: { names: readonly string[]; of?: string; below?: string }) => Promise<readonly FsAncestor[]>
    }

    /** The plugin's own JSON values, kept between Sessions. */
    store: {
      get: {
        (key: string): Promise<unknown>
        (key: string, options: { isVersioned: true }): Promise<{ value: unknown; version: number }>
      }
      set: {
        (key: string, value: unknown): Promise<void>
        (key: string, value: unknown, options: { ifVersion: number }): Promise<{ isSet: boolean; version: number }>
      }
      delete: {
        (key: string): Promise<void>
        (key: string, options: { ifVersion: number }): Promise<{ isDeleted: boolean; version: number }>
      }
      /** In the order they were first set. A later write keeps the key's place. */
      keys: () => Promise<string[]>
    }

    /**
     * Values of this Session, over `/clear` and a new start of the mod, until the
     * program ends. With `lasts: 'transcript'` they stay with the conversation
     * instead. A read while drawing draws that place again after a write.
     */
    state: {
      get: (ref: StateAddress) => Promise<{ value: unknown; version: number }>
      set: (
        ref: StateAddress,
        value: unknown,
        options?: { ifVersion?: number; lasts?: 'transcript' },
      ) => Promise<{ isSet: boolean; version: number }>
    }

    clock: {
      now: () => Promise<number>
      /** Counts as the hook's own time. */
      sleep: (ms: number, options?: { signal?: AbortSignal }) => Promise<void>
      after: (ms: number, fn: () => void) => Timer
      every: (ms: number, fn: () => void) => Timer
    }
  }

  export type PaneOpenArgs = {
    /** 1 to 64 letters, digits, `_` and `-`. */
    id: string
    /** Default: the id. */
    title?: string
    /** The pane gets the keys, if the prompt has them and is empty. Else it opens without. */
    focus?: true
    /** Escape in the pane closes it, and so does Escape at an empty prompt while nothing runs. */
    closeOnEscape?: true
    /** Toasts wait while this pane is the shown one. */
    holdToasts?: true
    backgroundColor?: Color
    /** A wish for the place above the prompt. */
    rows?: number
    /** A wish for the column. */
    columns?: number
    /** Taken. Ryuzi places the pane as if it were left out (third spec). */
    placement?: 'widget' | 'full'
    /** The answer comes when the pane closes, with `origin` and `value`. */
    wait?: true
  }

  export type CommandSpec = {
    /** 1 to 64 letters, digits, `_` and `-`, without the slash. */
    name: string
    description: string
    argumentHint?: string
    /** Runs at once while a Turn is running. Without it the command waits. */
    immediate?: true
    /** At most 8. A hook gets `name`, whichever was typed. */
    aliases?: readonly string[]
    /** Not in the menu and not in `/help`. Typed in full, it runs. */
    isHidden?: true
    /** Not offered in a print run. */
    isTerminalOnly?: true
    /** Taken and without effect. */
    isWorkspaceFree?: true
  }

  /** `provider` is `{ plugin: 'engine', tier: 'core' }` for Ryuzi's own rows. `isLocked`: managed settings own the value. */
  export type ConfigRow = {
    key: string
    label: string
    description?: string
    kind: 'boolean' | 'choice' | 'text' | 'number'
    value: boolean | string | number | readonly string[]
    options?: readonly string[]
    provider: { readonly plugin: string; readonly tier: string }
    isLocked: boolean
  }

  export type SettingsSource = 'user' | 'project' | 'local' | 'flag' | 'policy'

  export type FsBytes = { base64: string }
  export type FsEntry = { name: string; kind: 'file' | 'dir' | 'other'; size: number; mtimeMs: number; isLink: boolean }
  export type FsStat = {
    kind: 'file' | 'dir' | 'other'
    size: number
    mtimeMs: number
    isLink: boolean
    /** With `resolve`: the path with every link followed. */
    realPath?: string
    /** For `ifVersion` of `write` and `remove`. Read from the size and the times, above 0. Never to order by. */
    version?: number
  }
  export type FsAncestor = {
    /** The folder of the file, absolute. */
    dir: string
    /** The name as it was asked for. */
    name: string
    /** The file's text, with the texts that its `@` imports bring after it. */
    content: string
    /** The file and then each imported one, in the order they load. Their texts joined are `content`. */
    parts: readonly { path: string; content: string }[]
  }

  /** `plugin` and `key` are literals in the source. Only `id` may be computed. */
  export type StateAddress = { readonly plugin: string; readonly key: string; readonly id?: string }
  export type Timer = { cancel: () => void }

  // ------------------------------------------- the library, imported by its name

  /** A named value of `$.state` with what it is before the first write. */
  export type Atom<T> = { readonly ref: StateAddress; readonly initial: T; readonly shape?: string }
  export type Derived<T> = {
    readonly sources: readonly (Atom<unknown> | StateAddress)[]
    readonly compute: (...values: never[]) => T
  }
  type StateDollar = Pick<EngineInterface, 'state'>

  export const atom: <T>(ref: StateAddress, initial: T, options?: { shape: string }) => Atom<T>
  export const derive: <T>(
    sources: readonly (Atom<any> | Derived<any> | StateAddress)[],
    compute: (...values: any[]) => T,
  ) => Derived<T>
  /** The member of a family for the place that is drawn: `id` is `e.requestId`. */
  export const memberOf: <F extends Atom<any> | StateAddress>(family: F, e: { requestId: string }) => F
  export const read: <T>($: StateDollar, source: Atom<T> | Derived<T> | StateAddress) => Promise<T>
  /** Reads, changes and writes, and tries again when another write came between. */
  export const update: <T>(
    $: StateDollar,
    target: Atom<T> | StateAddress,
    change: (value: T) => T,
    options?: { lasts?: 'transcript' },
  ) => Promise<T>

  // -------------------------------------------------------------- the globals

  global {
    /** JSX calls these two; a mod may call them itself. */
    const h: (tag: unknown, props: Record<string, unknown> | null | undefined, ...children: unknown[]) => any
    const Fragment: (props: { children?: unknown }) => RenderElement

    interface AbortSignal {
      readonly aborted: boolean
      readonly reason: unknown
      throwIfAborted(): void
      addEventListener(type: 'abort', listener: () => void, options?: { once?: boolean }): void
      removeEventListener(type: 'abort', listener: () => void): void
    }
    var AbortSignal: {
      abort(reason?: unknown): AbortSignal
      timeout(milliseconds: number): AbortSignal
      any(signals: AbortSignal[]): AbortSignal
    }
    interface AbortController {
      readonly signal: AbortSignal
      abort(reason?: unknown): void
    }
    var AbortController: { new (): AbortController }

    interface TextEncoder {
      readonly encoding: string
      encode(input?: string): Uint8Array
    }
    var TextEncoder: { new (): TextEncoder }
    /** UTF-8 only. */
    interface TextDecoder {
      readonly encoding: string
      decode(input?: ArrayBufferView | ArrayBuffer): string
    }
    var TextDecoder: { new (label?: string): TextDecoder }

    interface URLSearchParams {
      append(name: string, value: string): void
      delete(name: string): void
      get(name: string): string | null
      getAll(name: string): string[]
      has(name: string): boolean
      set(name: string, value: string): void
      toString(): string
      forEach(callback: (value: string, key: string) => void): void
    }
    var URLSearchParams: { new (init?: string | Record<string, string> | string[][]): URLSearchParams }
    interface URL {
      hash: string
      host: string
      hostname: string
      href: string
      readonly origin: string
      password: string
      pathname: string
      port: string
      protocol: string
      search: string
      readonly searchParams: URLSearchParams
      username: string
      toString(): string
      toJSON(): string
    }
    var URL: { new (url: string, base?: string | URL): URL; canParse(url: string, base?: string): boolean }

    function atob(data: string): string
    function btoa(data: string): string
    /** Plain data, Date, RegExp, Map, Set, buffers and Error. */
    function structuredClone<T>(value: T): T
    var crypto: {
      readonly subtle: { digest(algorithm: string | { name: string }, data: ArrayBufferView | ArrayBuffer): Promise<ArrayBuffer> }
      randomUUID(): string
      getRandomValues<T extends ArrayBufferView>(array: T): T
    }
    var performance: { now(): number }

    // Not in the types of 2.1.358, but given by the code of 2.1.337 and here (D20 of ../spec.md).
    var console: Record<'log' | 'info' | 'warn' | 'error' | 'debug', (...values: unknown[]) => void>
    function setTimeout(callback: () => void, ms?: number): number
    function setInterval(callback: () => void, ms?: number): number
    function clearTimeout(id: number | undefined): void
    function clearInterval(id: number | undefined): void
  }
}
