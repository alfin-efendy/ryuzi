# Surface: F02 terminal interaction

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F02, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family".

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--ax-screen-reader` | option | chunk-ht86dyvc.js: "new wi("--ax-screen-reader","Render screen-reader friendly output (flat text, no decorative borders or anim" | R40 |
| `--brief` | option | chunk-ht86dyvc.js: "new wi("--brief","Turn on the SendUserMessage tool, which Claude uses to message you")),o.addOpt" | R19 |
| `--prefill` | option | chunk-ht86dyvc.js: "new wi("--prefill <text>","Pre-fill the prompt input with text without submitting it").hideHelp())" | R51 |
| `--prefill-b64` | option | chunk-ht86dyvc.js: "new wi("--prefill-b64 <b64>","Base64url-encoded --prefill value (deep-link shell-safe launch paths)")." | R51 |
| `/brief` | slash-command | chunk-q16xncwp.js: "type:"local-jsx",name:"brief"" | R19 |
| `/color` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"color"" | R31 |
| `/exit` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"exit"" | R60 |
| `/focus` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"focus"" | R18 |
| `/keybindings` | slash-command | chunk-apeq4vjx.js: "name:"keybindings",description:"Open your keyboard shortcuts file"" | R58 |
| `/powerup` | slash-command | chunk-apeq4vjx.js: "name:"powerup",description:"Learn Claude Code features in short lessons",requires:{ink:!0}};var oms={des" | R73 |
| `/scroll-speed` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"scroll-speed"" | R21 |
| `/statusline` | slash-command | chunk-apeq4vjx.js: "aliases:[],name:"statusline"" | R28 |
| `/terminal-setup` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"terminal-setup"" | R63 |
| `/theme` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"theme"" | R2 |
| `/tui` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"tui"" | R7 |
| `/wellbeing` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"wellbeing"" | R70 |
| `abovePrompt:focus` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x tab":"abovePrompt:focus"" | R57 |
| `abovePrompt:highlightNext` | keybinding-action | chunk-z0vtgbmd.js: "down:"abovePrompt:highlightNext"" | R57 |
| `abovePrompt:highlightPrevious` | keybinding-action | chunk-z0vtgbmd.js: "up:"abovePrompt:highlightPrevious"" | R57 |
| `abovePrompt:leave` | keybinding-action | chunk-z0vtgbmd.js: "escape:"abovePrompt:leave"" | R57 |
| `abovePrompt:next` | keybinding-action | chunk-z0vtgbmd.js: "tab:"abovePrompt:next"" | R57 |
| `abovePrompt:press` | keybinding-action | chunk-z0vtgbmd.js: "enter:"abovePrompt:press"" | R57 |
| `abovePrompt:previous` | keybinding-action | chunk-z0vtgbmd.js: ""shift+tab":"abovePrompt:previous"" | R57 |
| `abovePrompt:toggle` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+a":"abovePrompt:toggle"" | R57 |
| `agents:find` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+f":"agents:find"" | R57 |
| `agents:nextGroup` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+down":"agents:nextGroup"" | R57 |
| `agents:previousGroup` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+up":"agents:previousGroup"" | R57 |
| `agents:rename` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+r":"agents:rename"" | R57 |
| `agents:setGroup` | keybinding-action | chunk-z0vtgbmd.js: ""agents:setGroup"" | R57 |
| `agents:switchView` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+s":"agents:switchView"" | R57 |
| `agents:togglePin` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+t":"agents:togglePin"" | R57 |
| `app:closeSession` | keybinding-action | chunk-z0vtgbmd.js: ""app:closeSession"" | R57 |
| `app:cycleDiffBase` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x b":"app:cycleDiffBase"" | R57 |
| `app:diffFileListDown` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+down":"app:diffFileListDown"" | R57 |
| `app:diffFileListUp` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+up":"app:diffFileListUp"" | R57 |
| `app:exit` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+d":"app:exit"" | R59 |
| `app:interrupt` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+c":"app:interrupt"" | R59 |
| `app:openArtifact` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+]":"app:openArtifact"" | R69 |
| `app:redraw` | keybinding-action | chunk-z0vtgbmd.js: ""app:redraw"" | R57 |
| `app:toggleBrief` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+shift+b":"app:toggleBrief"" | R19 |
| `app:toggleDiffNoiseFilter` | keybinding-action | chunk-z0vtgbmd.js: ""app:toggleDiffNoiseFilter"" | R57 |
| `app:toggleDiffPreSession` | keybinding-action | chunk-z0vtgbmd.js: ""app:toggleDiffPreSession"" | R57 |
| `app:toggleReplTab` | keybinding-action | chunk-z0vtgbmd.js: ""app:toggleReplTab"" | R57 |
| `app:toggleTerminal` | keybinding-action | chunk-z0vtgbmd.js: ""app:toggleTerminal"" | R57 |
| `app:toggleTodos` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+t":"app:toggleTodos"" | R57 |
| `app:toggleTranscript` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+o":"app:toggleTranscript"" | R17 |
| `attachments:exit` | keybinding-action | chunk-z0vtgbmd.js: "down:"attachments:exit"" | R43 |
| `attachments:next` | keybinding-action | chunk-z0vtgbmd.js: "right:"attachments:next"" | R43 |
| `attachments:previous` | keybinding-action | chunk-z0vtgbmd.js: "left:"attachments:previous"" | R43 |
| `attachments:remove` | keybinding-action | chunk-z0vtgbmd.js: "backspace:"attachments:remove"" | R43 |
| `autocomplete:accept` | keybinding-action | chunk-z0vtgbmd.js: "tab:"autocomplete:accept"" | R57 |
| `autocomplete:dismiss` | keybinding-action | chunk-z0vtgbmd.js: "escape:"autocomplete:dismiss"" | R57 |
| `autocomplete:next` | keybinding-action | chunk-z0vtgbmd.js: "down:"autocomplete:next"" | R57 |
| `autocomplete:previous` | keybinding-action | chunk-z0vtgbmd.js: "up:"autocomplete:previous"" | R57 |
| `chat:attentionDown` | keybinding-action | chunk-z0vtgbmd.js: ""chat:attentionDown"" | R57 |
| `chat:attentionUp` | keybinding-action | chunk-z0vtgbmd.js: ""chat:attentionUp"" | R57 |
| `chat:cancel` | keybinding-action | chunk-z0vtgbmd.js: "escape:"chat:cancel"" | R57 |
| `chat:clearInput` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+l":"chat:clearInput"" | R48 |
| `chat:clearScreen` | keybinding-action | chunk-z0vtgbmd.js: ""cmd+k":"chat:clearScreen"" | R48 |
| `chat:cycleMode` | keybinding-action | chunk-z0vtgbmd.js: ""chat:cycleMode"" | R57 |
| `chat:cycleProactivity` | keybinding-action | chunk-z0vtgbmd.js: ""chat:cycleProactivity"" | R57 |
| `chat:decreaseEffort` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+-":"chat:decreaseEffort"" | R57 |
| `chat:defaultToNewerModel` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+y":"chat:defaultToNewerModel"" | R57 |
| `chat:externalEditor` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+e":"chat:externalEditor"" | R49 |
| `chat:fastMode` | keybinding-action | chunk-z0vtgbmd.js: ""meta+o":"chat:fastMode"" | R57 |
| `chat:imagePaste` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+v":"chat:imagePaste"" | R43 |
| `chat:increaseEffort` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+=":"chat:increaseEffort"" | R57 |
| `chat:killAgents` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+k":"chat:killAgents"" | R57 |
| `chat:modelPicker` | keybinding-action | chunk-z0vtgbmd.js: ""meta+p":"chat:modelPicker"" | R57 |
| `chat:newline` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+j":"chat:newline"" | R41 |
| `chat:queueSubmit` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x enter":"chat:queueSubmit"" | R55 |
| `chat:sendNow` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+s":"chat:sendNow"" | R55 |
| `chat:stash` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+s":"chat:stash"" | R46 |
| `chat:submit` | keybinding-action | chunk-z0vtgbmd.js: "enter:"chat:submit"" | R41 |
| `chat:thinkingToggle` | keybinding-action | chunk-z0vtgbmd.js: ""meta+t":"chat:thinkingToggle"" | R57 |
| `chat:undo` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+_":"chat:undo"" | R47 |
| `chat:workflowKeywordToggle` | keybinding-action | chunk-z0vtgbmd.js: ""meta+w":"chat:workflowKeywordToggle"" | R57 |
| `command:compact` | keybinding-action | chunk-z0vtgbmd.js: ""command:compact"" | R57 |
| `command:help` | keybinding-action | chunk-z0vtgbmd.js: ""command:help"" | R57 |
| `confirm:cycleMode` | keybinding-action | chunk-z0vtgbmd.js: ""confirm:cycleMode"" | R57 |
| `confirm:next` | keybinding-action | chunk-z0vtgbmd.js: "down:"confirm:next"" | R57 |
| `confirm:nextField` | keybinding-action | chunk-z0vtgbmd.js: "tab:"confirm:nextField"" | R57 |
| `confirm:no` | keybinding-action | chunk-z0vtgbmd.js: "escape:"confirm:no"" | R57 |
| `confirm:previous` | keybinding-action | chunk-z0vtgbmd.js: "up:"confirm:previous"" | R57 |
| `confirm:previousField` | keybinding-action | chunk-z0vtgbmd.js: ""confirm:previousField"" | R57 |
| `confirm:toggle` | keybinding-action | chunk-z0vtgbmd.js: "space:"confirm:toggle"" | R57 |
| `confirm:yes` | keybinding-action | chunk-z0vtgbmd.js: "enter:"confirm:yes"" | R57 |
| `diff:back` | keybinding-action | chunk-z0vtgbmd.js: ""diff:back"" | R57 |
| `diff:dismiss` | keybinding-action | chunk-z0vtgbmd.js: "escape:"diff:dismiss"" | R57 |
| `diff:nextFile` | keybinding-action | chunk-z0vtgbmd.js: "down:"diff:nextFile"" | R57 |
| `diff:nextSource` | keybinding-action | chunk-z0vtgbmd.js: "right:"diff:nextSource"" | R57 |
| `diff:previousFile` | keybinding-action | chunk-z0vtgbmd.js: "up:"diff:previousFile"" | R57 |
| `diff:previousSource` | keybinding-action | chunk-z0vtgbmd.js: "left:"diff:previousSource"" | R57 |
| `diff:viewDetails` | keybinding-action | chunk-z0vtgbmd.js: ""diff:viewDetails"" | R57 |
| `effortSlider:adaptive` | keybinding-action | chunk-z0vtgbmd.js: ""effortSlider:adaptive"" | R57 |
| `effortSlider:decreaseEffort` | keybinding-action | chunk-z0vtgbmd.js: "left:"effortSlider:decreaseEffort"" | R57 |
| `effortSlider:increaseEffort` | keybinding-action | chunk-z0vtgbmd.js: "right:"effortSlider:increaseEffort"" | R57 |
| `effortSlider:thisSessionOnly` | keybinding-action | chunk-z0vtgbmd.js: "s:"effortSlider:thisSessionOnly"" | R57 |
| `effortSlider:toggleUltracode` | keybinding-action | chunk-z0vtgbmd.js: "tab:"effortSlider:toggleUltracode"" | R57 |
| `feedbackSurvey:bad` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x 1":"feedbackSurvey:bad"" | R39 |
| `feedbackSurvey:fine` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x 2":"feedbackSurvey:fine"" | R39 |
| `feedbackSurvey:good` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x 3":"feedbackSurvey:good"" | R39 |
| `footer:clearSelection` | keybinding-action | chunk-z0vtgbmd.js: "escape:"footer:clearSelection"" | R30 |
| `footer:close` | keybinding-action | chunk-z0vtgbmd.js: "x:"footer:close"" | R30 |
| `footer:dismiss` | keybinding-action | chunk-z0vtgbmd.js: ""footer:dismiss"" | R30 |
| `footer:down` | keybinding-action | chunk-z0vtgbmd.js: "down:"footer:down"" | R30 |
| `footer:next` | keybinding-action | chunk-z0vtgbmd.js: "right:"footer:next"" | R30 |
| `footer:openSelected` | keybinding-action | chunk-z0vtgbmd.js: "enter:"footer:openSelected"" | R30 |
| `footer:previous` | keybinding-action | chunk-z0vtgbmd.js: "left:"footer:previous"" | R30 |
| `footer:up` | keybinding-action | chunk-z0vtgbmd.js: "up:"footer:up"" | R30 |
| `heldMessage:alwaysDeliver` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x a":"heldMessage:alwaysDeliver"" | R57 |
| `help:dismiss` | keybinding-action | chunk-z0vtgbmd.js: "escape:"help:dismiss"" | R57 |
| `history:next` | keybinding-action | chunk-z0vtgbmd.js: "down:"history:next"" | R44 |
| `history:previous` | keybinding-action | chunk-z0vtgbmd.js: "up:"history:previous"" | R44 |
| `history:search` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+r":"history:search"" | R45 |
| `historySearch:accept` | keybinding-action | chunk-z0vtgbmd.js: "escape:"historySearch:accept"" | R45 |
| `historySearch:cancel` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+c":"historySearch:cancel"" | R45 |
| `historySearch:cycleScope` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+s":"historySearch:cycleScope"" | R45 |
| `historySearch:execute` | keybinding-action | chunk-z0vtgbmd.js: "enter:"historySearch:execute"" | R45 |
| `historySearch:next` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+r":"historySearch:next"" | R45 |
| `messageSelector:bottom` | keybinding-action | chunk-z0vtgbmd.js: ""messageSelector:bottom"" | R57 |
| `messageSelector:down` | keybinding-action | chunk-z0vtgbmd.js: ""messageSelector:down"" | R57 |
| `messageSelector:select` | keybinding-action | chunk-z0vtgbmd.js: ""messageSelector:select"" | R57 |
| `messageSelector:top` | keybinding-action | chunk-z0vtgbmd.js: ""messageSelector:top"" | R57 |
| `messageSelector:up` | keybinding-action | chunk-z0vtgbmd.js: ""messageSelector:up"" | R57 |
| `modelPicker:decreaseEffort` | keybinding-action | chunk-z0vtgbmd.js: "left:"modelPicker:decreaseEffort"" | R57 |
| `modelPicker:increaseEffort` | keybinding-action | chunk-z0vtgbmd.js: "right:"modelPicker:increaseEffort"" | R57 |
| `modelPicker:thisSessionOnly` | keybinding-action | chunk-z0vtgbmd.js: "s:"modelPicker:thisSessionOnly"" | R57 |
| `pane:bottom` | keybinding-action | chunk-z0vtgbmd.js: "end:"pane:bottom"" | R57 |
| `pane:close` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x x":"pane:close"" | R57 |
| `pane:grow` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x left":"pane:grow"" | R57 |
| `pane:next` | keybinding-action | chunk-z0vtgbmd.js: ""pane:next"" | R57 |
| `pane:pageDown` | keybinding-action | chunk-z0vtgbmd.js: "pagedown:"pane:pageDown"" | R57 |
| `pane:pageUp` | keybinding-action | chunk-z0vtgbmd.js: "pageup:"pane:pageUp"" | R57 |
| `pane:previous` | keybinding-action | chunk-z0vtgbmd.js: ""pane:previous"" | R57 |
| `pane:scrollDown` | keybinding-action | chunk-z0vtgbmd.js: "down:"pane:scrollDown"" | R57 |
| `pane:scrollUp` | keybinding-action | chunk-z0vtgbmd.js: "up:"pane:scrollUp"" | R57 |
| `pane:shrink` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x right":"pane:shrink"" | R57 |
| `pane:top` | keybinding-action | chunk-z0vtgbmd.js: "home:"pane:top"" | R57 |
| `permission:toggleDebug` | keybinding-action | chunk-z0vtgbmd.js: ""permission:toggleDebug"" | R57 |
| `permissionPrompt:allowBlockedOnce` | keybinding-action | strings 2.1.358: "permissionPrompt:allowBlockedOnce" | R57 |
| `permissionPrompt:denyBlocked` | keybinding-action | changelog 2.1.353: "Added `ctrl+x d` to deny a blocked site or command" | R57 |
| `permissionPrompt:reportUnwanted` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+r":"permissionPrompt:reportUnwanted"" | R57 |
| `plugin:cycleMarketplace` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+s":"plugin:cycleMarketplace"" | R57 |
| `plugin:favorite` | keybinding-action | chunk-z0vtgbmd.js: "f:"plugin:favorite"" | R57 |
| `plugin:install` | keybinding-action | chunk-z0vtgbmd.js: "i:"plugin:install"" | R57 |
| `plugin:toggle` | keybinding-action | chunk-z0vtgbmd.js: "space:"plugin:toggle"" | R57 |
| `proactivityMenu:nextMode` | keybinding-action | chunk-z0vtgbmd.js: ""proactivityMenu:nextMode"" | R57 |
| `proactivityMenu:previousMode` | keybinding-action | chunk-z0vtgbmd.js: ""proactivityMenu:previousMode"" | R57 |
| `scroll:bottom` | keybinding-action | chunk-z0vtgbmd.js: ""shift+g":"scroll:bottom"" | R20 |
| `scroll:fullPageDown` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+f":"scroll:fullPageDown"" | R20 |
| `scroll:fullPageUp` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+b":"scroll:fullPageUp"" | R20 |
| `scroll:halfPageDown` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+d":"scroll:halfPageDown"" | R20 |
| `scroll:halfPageUp` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+u":"scroll:halfPageUp"" | R20 |
| `scroll:lineDown` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+n":"scroll:lineDown"" | R20 |
| `scroll:lineUp` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+p":"scroll:lineUp"" | R20 |
| `scroll:pageDown` | keybinding-action | chunk-z0vtgbmd.js: "pagedown:"scroll:pageDown"" | R20 |
| `scroll:pageUp` | keybinding-action | chunk-z0vtgbmd.js: "pageup:"scroll:pageUp"" | R20 |
| `scroll:top` | keybinding-action | chunk-z0vtgbmd.js: "g:"scroll:top"" | R20 |
| `select:accept` | keybinding-action | chunk-z0vtgbmd.js: "space:"select:accept"" | R57 |
| `select:cancel` | keybinding-action | chunk-z0vtgbmd.js: "escape:"select:cancel"" | R57 |
| `select:first` | keybinding-action | chunk-z0vtgbmd.js: "home:"select:first"" | R57 |
| `select:last` | keybinding-action | chunk-z0vtgbmd.js: "end:"select:last"" | R57 |
| `select:next` | keybinding-action | chunk-z0vtgbmd.js: "down:"select:next"" | R57 |
| `select:pageDown` | keybinding-action | chunk-z0vtgbmd.js: "pagedown:"select:pageDown"" | R57 |
| `select:pageUp` | keybinding-action | chunk-z0vtgbmd.js: "pageup:"select:pageUp"" | R57 |
| `select:previous` | keybinding-action | chunk-z0vtgbmd.js: "up:"select:previous"" | R57 |
| `selection:clear` | keybinding-action | chunk-z0vtgbmd.js: ""selection:clear"" | R22 |
| `selection:copy` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+shift+c":"selection:copy"" | R22 |
| `selection:extendDown` | keybinding-action | chunk-z0vtgbmd.js: ""shift+down":"selection:extendDown"" | R22 |
| `selection:extendLeft` | keybinding-action | chunk-z0vtgbmd.js: ""shift+left":"selection:extendLeft"" | R22 |
| `selection:extendLineEnd` | keybinding-action | chunk-z0vtgbmd.js: ""shift+end":"selection:extendLineEnd"" | R22 |
| `selection:extendLineStart` | keybinding-action | chunk-z0vtgbmd.js: ""shift+home":"selection:extendLineStart"" | R22 |
| `selection:extendRight` | keybinding-action | chunk-z0vtgbmd.js: ""shift+right":"selection:extendRight"" | R22 |
| `selection:extendUp` | keybinding-action | chunk-z0vtgbmd.js: ""shift+up":"selection:extendUp"" | R22 |
| `selection:openLink` | keybinding-action | strings 2.1.358: "selection:openLink" | R22 |
| `settings:fixUsage` | keybinding-action | chunk-z0vtgbmd.js: "f:"settings:fixUsage"" | R57 |
| `settings:periodDay` | keybinding-action | chunk-z0vtgbmd.js: "d:"settings:periodDay"" | R57 |
| `settings:periodWeek` | keybinding-action | chunk-z0vtgbmd.js: "w:"settings:periodWeek"" | R57 |
| `settings:retry` | keybinding-action | chunk-z0vtgbmd.js: "r:"settings:retry"" | R57 |
| `settings:search` | keybinding-action | chunk-z0vtgbmd.js: ""/":"settings:search"" | R57 |
| `settings:sortByTokens` | keybinding-action | chunk-z0vtgbmd.js: "t:"settings:sortByTokens"" | R57 |
| `strip:jump1` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump1"" | R57 |
| `strip:jump2` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump2"" | R57 |
| `strip:jump3` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump3"" | R57 |
| `strip:jump4` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump4"" | R57 |
| `strip:jump5` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump5"" | R57 |
| `strip:jump6` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump6"" | R57 |
| `strip:jump7` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump7"" | R57 |
| `strip:jump8` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump8"" | R57 |
| `strip:jump9` | keybinding-action | chunk-z0vtgbmd.js: ""strip:jump9"" | R57 |
| `strip:new` | keybinding-action | chunk-z0vtgbmd.js: ""strip:new"" | R57 |
| `strip:next` | keybinding-action | chunk-z0vtgbmd.js: ""strip:next"" | R57 |
| `strip:previous` | keybinding-action | chunk-z0vtgbmd.js: ""strip:previous"" | R57 |
| `strip:tabNext` | keybinding-action | chunk-z0vtgbmd.js: ""strip:tabNext"" | R57 |
| `strip:tabPrevious` | keybinding-action | chunk-z0vtgbmd.js: ""strip:tabPrevious"" | R57 |
| `strip:toggle` | keybinding-action | chunk-z0vtgbmd.js: ""strip:toggle"" | R57 |
| `strip:viewAll` | keybinding-action | chunk-z0vtgbmd.js: ""strip:viewAll"" | R57 |
| `tabs:next` | keybinding-action | chunk-z0vtgbmd.js: "tab:"tabs:next"" | R57 |
| `tabs:previous` | keybinding-action | chunk-z0vtgbmd.js: ""shift+tab":"tabs:previous"" | R57 |
| `task:background` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+x ctrl+b":"task:background"" | R57 |
| `theme:editCustom` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+e":"theme:editCustom"" | R3 |
| `theme:toggleSyntaxHighlighting` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+t":"theme:toggleSyntaxHighlighting"" | R4 |
| `transcript:exit` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+c":"transcript:exit"" | R17 |
| `transcript:toggleShowAll` | keybinding-action | chunk-z0vtgbmd.js: ""ctrl+e":"transcript:toggleShowAll"" | R17 |
| `voice:pushToTalk` | keybinding-action | chunk-z0vtgbmd.js: "space:"voice:pushToTalk"" | R68 |
| `copyOnSelect` | setting-key | chunk-48dbct1s.js: ""copyOnSelect","leftArrowOpensAgents","defaultToAgentsView","prStatusFoote" | R22 |
| `agentPushNotifEnabled` | setting-key | chunk-w5hzhzjk.js: "agentPushNotifEnabled:()=>M().optional().describe("Allow Claude to push proactive mobile notifications"" | R36 |
| `autoScrollEnabled` | setting-key | chunk-w5hzhzjk.js: "autoScrollEnabled:()=>M().optional().describe("Auto-scroll the conversation view to bottom (fullscreen mode only)"" | R20 |
| `breakReminder` | setting-key | chunk-w5hzhzjk.js: "breakReminder:()=>u({enabled:M().optional().describe("Show a friendly nudge after sustained continuous use (default false). Must be true for the" | R38 |
| `clawdFileProgressEnabled` | setting-key | chunk-w5hzhzjk.js: ",clawdFileProgressEnabled:()=>M().optional().describe("@internal Whether to show Clawd, Claude Code's mascot, " | R72 |
| `companyAnnouncements` | setting-key | chunk-w5hzhzjk.js: "companyAnnouncements:()=>P(n()).optional().describe("Company announcements to display at startup (one will be randomly selected if multiple are provided)"" | R37 |
| `defaultShell` | setting-key | chunk-w5hzhzjk.js: ",defaultShell:()=>B(["bash","powershell"]).optional().describe("Default shell for input-box ! commands. Defa" | R67 |
| `diffSidebarOpen` | setting-key | chunk-48dbct1s.js: ""diffSidebarOpen","messageIdleNotifThresholdMs","autoConnectIde","autoInstall" | R74 |
| `editorMode` | setting-key | chunk-w5hzhzjk.js: "editorMode:()=>B(WSl).optional().catch(void 0).describe("Key binding mode for the prompt input"" | R50 |
| `emojiCompletionEnabled` | setting-key | chunk-w5hzhzjk.js: "emojiCompletionEnabled:()=>M().optional().describe("When false, the :emoji: shortcode typeahead (the suggestion popup and the :name: inline replacement) is" | R52 |
| `externalEditorContext` | setting-key | chunk-48dbct1s.js: ""externalEditorContext","showMessageTimestamps","diffTool","env","tipsHistory","tod" | R49 |
| `feedbackSurveyRate` | setting-key | chunk-w5hzhzjk.js: "feedbackSurveyRate:()=>T().min(0).max(1).optional().describe("Probability (0\u20131) that the session quality survey appears when eligible. 0.05 is a reasonable starting" | R39 |
| `footerLinksRegexes` | setting-key | chunk-w5hzhzjk.js: "footerLinksRegexes:()=>P(Op().catch(Di)).transform((l)=>l.filter((c)=>c!==Di)).optional().catch(void 0).describe("Extra clickable footer badges that appear when a regex matches turn output (tool results" | R30 |
| `inputNeededNotifEnabled` | setting-key | chunk-w5hzhzjk.js: "inputNeededNotifEnabled:()=>M().optional().describe("Push to mobile when a permission prompt or question is waiting"" | R36 |
| `keybindingFlavor` | setting-key | chunk-w5hzhzjk.js: "keybindingFlavor:()=>B(["classic","readline"]).optional().catch(void 0).describe("Deprecated: no longer has any effect. The prompt's word-editing keys always follow Bash (readline)" | R71 |
| `maxProseWidth` | setting-key | chunk-w5hzhzjk.js: "maxProseWidth:()=>T().int().min(40).optional().catch(void 0).describe("Maximum width, in terminal columns, of the prose in Claude's responses (paragraphs, headings, lists," | R13 |
| `preferredNotifChannel` | setting-key | chunk-w5hzhzjk.js: "preferredNotifChannel:()=>B($Ue).optional().catch(void 0).describe("Preferred OS notification channel"" | R35 |
| `prefersReducedMotion` | setting-key | chunk-w5hzhzjk.js: "prefersReducedMotion:()=>M().optional().describe("Reduce or disable animations for accessibility (spinner shimmer, flash effects, etc.)"" | R25 |
| `prStatusFooterEnabled` | setting-key | chunk-7efwbsvy.js: "return _e().prStatusFooterEnabled??!0" | R30 |
| `prUrlTemplate` | setting-key | chunk-w5hzhzjk.js: ",prUrlTemplate:()=>n().optional().describe('URL template for PR links in the footer link badges and inline me" | R30 |
| `quietHours` | setting-key | chunk-w5hzhzjk.js: "quietHours:()=>u({enabled:M().optional().describe("Show a one-time nudge when you start or keep using the CLI inside your quiet-hours" | R38 |
| `respondToBashCommands` | setting-key | chunk-w5hzhzjk.js: ",respondToBashCommands:()=>M().optional().describe("Whether Claude responds after an input-box ! bash command " | R67 |
| `showMessageTimestamps` | setting-key | chunk-w5hzhzjk.js: "showMessageTimestamps:()=>M().optional().describe("Stamp each message with its arrival time"" | R23 |
| `showNotificationPreviews` | setting-key | strings 2.1.358: "showNotificationPreviews" | R35 |
| `spellcheck` | setting-key | chunk-w5hzhzjk.js: "spellcheck:()=>u({enabled:M().optional().catch(void 0).describe("Turn on spell checking of the prompt input (default: false)"" | R53 |
| `spinnerTipsEnabled` | setting-key | chunk-w5hzhzjk.js: "spinnerTipsEnabled:()=>M().optional().describe("Whether to show tips in the spinner"" | R24 |
| `spinnerTipsOverride` | setting-key | chunk-w5hzhzjk.js: "spinnerTipsOverride:()=>u({excludeDefault:M().optional().catch(void 0),tips:kyl().optional(),tipsFile:n().optional().catch(void 0).describe("Absolute or ~/ local path to a JSON file holding an array of" | R24 |
| `spinnerVerbs` | setting-key | chunk-w5hzhzjk.js: "spinnerVerbs:()=>u({mode:B(["append","replace"]),verbs:P(n())}).optional().describe('Customize spinner verbs. mode: "append" adds verbs to defaults, "replace" uses only your verbs.'" | R24 |
| `statusLine` | setting-key | chunk-w5hzhzjk.js: "statusLine:()=>u({type:x("command"),command:n(),padding:T().optional(),refreshInterval:T().min(1).optional().catch(void 0).describe("Re-run the status line command every N seconds in addition to event-driven updates"" | R27 |
| `subagentStatusLine` | setting-key | chunk-w5hzhzjk.js: "subagentStatusLine:()=>u({type:x("command"),command:n()}).optional().catch(void 0).describe("Deprecated: still works, and will stop working in a future release. Custom per-subagent status" | R29 |
| `syntaxHighlightingDisabled` | setting-key | chunk-w5hzhzjk.js: "syntaxHighlightingDisabled:()=>M().optional().describe("Whether to disable syntax highlighting in diffs"" | R4 |
| `terminalProgressBarEnabled` | setting-key | chunk-w5hzhzjk.js: "terminalProgressBarEnabled:()=>M().optional().describe("Emit OSC 9;4 progress sequences during long operations"" | R33 |
| `terminalTitleFromRename` | setting-key | chunk-w5hzhzjk.js: "terminalTitleFromRename:()=>M().optional().describe("Whether /rename updates the terminal tab title (defaults to true). Set to false to keep" | R32 |
| `theme` | setting-key | chunk-w5hzhzjk.js: "theme:()=>ct([B(XNt),n().startsWith("custom:").transform((l)=>l)]).optional().catch(void 0).describe("Color theme for the UI"" | R2 |
| `timeFormat` | setting-key | chunk-w5hzhzjk.js: "timeFormat:()=>ct([B(ibn),n()]).optional().describe('Clock format for times shown in the UI: "auto" (default, follows the locale), "12-hour", "24-hour"," | R23 |
| `timeZone` | setting-key | chunk-w5hzhzjk.js: "timeZone:()=>n().optional().describe('IANA time zone for times shown in the UI, e.g. "UTC" or "Europe/Dublin". Default: the" | R23 |
| `tui` | setting-key | chunk-w5hzhzjk.js: "tui:()=>B(["default","fullscreen"]).optional().describe('Terminal UI renderer. "fullscreen" uses the flicker-free alt-screen renderer with virtualized scrollback (equivalent to CLAUDE_CODE_NO_FLICKER=1)." | R6 |
| `verbose` | setting-key | chunk-w5hzhzjk.js: "verbose:()=>M().optional().describe("Show full tool output instead of truncated summaries"" | R16 |
| `viewMode` | setting-key | chunk-w5hzhzjk.js: "viewMode:()=>B(["default","verbose","focus"]).optional().catch(void 0).describe("Default transcript view mode on startup"" | R16 |
| `vimInsertModeRemaps` | setting-key | chunk-w5hzhzjk.js: "vimInsertModeRemaps:()=>Te(n(),ce()).optional().catch(void 0).describe('Vim INSERT-mode key-sequence remaps, e.g. {"jj": "" | R50 |
| `wheelScrollAccelerationEnabled` | setting-key | chunk-w5hzhzjk.js: "wheelScrollAccelerationEnabled:()=>M().optional().describe("Ramp mouse-wheel scroll speed during fast scrolls (fullscreen mode only)"" | R21 |
| `CLAUDE_CODE_BRIEF` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_BRIEF:()=>fi,CLAUDE_CODE_BRIEF_UPLOAD:()=>Ki" | R19 |
| `ALACRITTY_LOG` | env-var | chunk-gw03y702.js: "ALACRITTY_LOG:()=>NT" | R64 |
| `ALACRITTY_WINDOW_ID` | env-var | chunk-gw03y702.js: "ALACRITTY_WINDOW_ID:()=>lT" | R64 |
| `APPDATA` | env-var | chunk-vd2jpngb.js: "if(ct()==="win32"){let T=r.APPDATA;if(T)d.push(Le(T,"alacritty","alacritty.toml"))}" | R63 |
| `CLAUDE_AFK_COUNTDOWN_MS` | env-var | chunk-gw03y702.js: "CLAUDE_AFK_COUNTDOWN_MS:()=>MN" | R72 |
| `CLAUDE_AFK_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_AFK_TIMEOUT_MS:()=>aN" | R72 |
| `CLAUDE_AX_ANNOUNCEMENT_HOLD_MS` | env-var | chunk-gw03y702.js: "CLAUDE_AX_ANNOUNCEMENT_HOLD_MS:()=>ME" | R40 |
| `CLAUDE_AX_PREPARK_MS` | env-var | chunk-gw03y702.js: "CLAUDE_AX_PREPARK_MS:()=>PE" | R40 |
| `CLAUDE_AX_REWRITE_HELD_ANNOUNCEMENT` | env-var | chunk-gw03y702.js: "CLAUDE_AX_REWRITE_HELD_ANNOUNCEMENT:()=>aE" | R40 |
| `CLAUDE_AX_SCREEN_READER_FROM_EDITOR` | env-var | chunk-gw03y702.js: "CLAUDE_AX_SCREEN_READER_FROM_EDITOR:()=>NE" | R40 |
| `CLAUDE_AX_SCREEN_READER` | env-var | chunk-gw03y702.js: "CLAUDE_AX_SCREEN_READER:()=>xE" | R40 |
| `CLAUDE_AX_STARTUP_QUIET_MS` | env-var | chunk-gw03y702.js: "CLAUDE_AX_STARTUP_QUIET_MS:()=>lE" | R40 |
| `CLAUDE_CODE_ACCESSIBILITY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ACCESSIBILITY:()=>ln" | R40 |
| `CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT:()=>bE" | R6 |
| `CLAUDE_CODE_ALTGR_AS_TEXT` | env-var | chunk-ajg1nr7c.js: "let t=e.CLAUDE_CODE_ALTGR_AS_TEXT" | R56 |
| `CLAUDE_CODE_DEBUG_REPAINTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DEBUG_REPAINTS:()=>B_" | R66 |
| `CLAUDE_CODE_DIM_BEHIND_DIALOGS` | env-var | changelog 2.1.353: "set `CLAUDE_CODE_DIM_BEHIND_DIALOGS=0` to turn this off" | R88 |
| `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN:()=>vr" | R6 |
| `CLAUDE_CODE_DISABLE_AWAITING_USER_IDLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AWAITING_USER_IDLE:()=>Zr" | R72 |
| `CLAUDE_CODE_DISABLE_EARLY_KEY_GUARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EARLY_KEY_GUARD:()=>Ke" | R72 |
| `CLAUDE_CODE_DISABLE_EMPTY_CLASSIC_DISPATCH_SKIP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EMPTY_CLASSIC_DISPATCH_SKIP:()=>Ue" | R72 |
| `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY:()=>Ne" | R39 |
| `CLAUDE_CODE_DISABLE_IN_PLACE_DELTAS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_IN_PLACE_DELTAS:()=>Cs" | R72 |
| `CLAUDE_CODE_DISABLE_LAUNCH_COMPOSER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LAUNCH_COMPOSER:()=>Be" | R72 |
| `CLAUDE_CODE_DISABLE_LAYOUT_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LAYOUT_CHECK:()=>zr" | R72 |
| `CLAUDE_CODE_DISABLE_LONE_SEC_DEFAULT_SHORTCUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LONE_SEC_DEFAULT_SHORTCUT:()=>ue" | R72 |
| `CLAUDE_CODE_DISABLE_MOUSE_CLICKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MOUSE_CLICKS:()=>Ye" | R22 |
| `CLAUDE_CODE_DISABLE_MOUSE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MOUSE:()=>We" | R22 |
| `CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK:()=>we" | R35 |
| `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_TERMINAL_TITLE:()=>Is" | R32 |
| `CLAUDE_CODE_DISABLE_VIRTUAL_SCROLL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_VIRTUAL_SCROLL:()=>Ps" | R6 |
| `CLAUDE_CODE_ENABLE_LAUNCH_COMPOSER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_LAUNCH_COMPOSER:()=>Ws" | R72 |
| `CLAUDE_CODE_ENABLE_MENU_KIND_LANES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_MENU_KIND_LANES:()=>Ys" | R72 |
| `CLAUDE_CODE_EXIT_AFTER_FIRST_RENDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXIT_AFTER_FIRST_RENDER:()=>zi" | R66 |
| `CLAUDE_CODE_FLEETVIEW_SIMPLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FLEETVIEW_SIMPLE:()=>gs" | R72 |
| `CLAUDE_CODE_FOOTER_INDICATOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FOOTER_INDICATOR:()=>ip" | R30 |
| `CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL:()=>_x" | R8 |
| `CLAUDE_CODE_FORCE_STRIKETHROUGH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_STRIKETHROUGH:()=>_D" | R5 |
| `CLAUDE_CODE_FORCE_SYNC_OUTPUT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_SYNC_OUTPUT:()=>Ca" | R72 |
| `CLAUDE_CODE_FORCE_TIP_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_TIP_ID:()=>lp" | R24 |
| `CLAUDE_CODE_FRAME_TIMING_LOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FRAME_TIMING_LOG:()=>d_" | R66 |
| `CLAUDE_CODE_FRAME_TIMING_SAMPLE_EVERY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FRAME_TIMING_SAMPLE_EVERY:()=>f_" | R66 |
| `CLAUDE_CODE_HIDE_CWD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HIDE_CWD:()=>qC" | R10 |
| `CLAUDE_CODE_HIDE_SETTINGS_HINT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HIDE_SETTINGS_HINT:()=>up" | R30 |
| `CLAUDE_CODE_HORIZONTAL_SCROLL` | env-var | changelog 2.1.354: "set `CLAUDE_CODE_HORIZONTAL_SCROLL=0` to wrap them instead" | R90 |
| `CLAUDE_CODE_HOVER_REST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOVER_REST:()=>vs" | R72 |
| `CLAUDE_CODE_IMAGE_THUMBNAILS` | env-var | changelog 2.1.353: "set `CLAUDE_CODE_IMAGE_THUMBNAILS=0` to turn them off" | R92 |
| `CLAUDE_CODE_KB_COHESION_FIXES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_KB_COHESION_FIXES:()=>Nn" | R72 |
| `CLAUDE_CODE_NATIVE_CURSOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NATIVE_CURSOR:()=>LD" | R40 |
| `CLAUDE_CODE_NEW_RENDERER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NEW_RENDERER:()=>TD" | R6 |
| `CLAUDE_CODE_NO_FLICKER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_NO_FLICKER:()=>RD" | R6 |
| `CLAUDE_CODE_PLAIN_DELTA_DIRECT_WRITE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAIN_DELTA_DIRECT_WRITE:()=>Gx" | R72 |
| `CLAUDE_CODE_PLAIN_DELTA_FAST_PATH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PLAIN_DELTA_FAST_PATH:()=>Hx" | R72 |
| `CLAUDE_CODE_POWERUP_ONBOARDING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_POWERUP_ONBOARDING:()=>nU" | R73 |
| `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_QUESTION_PREVIEW_FORMAT:()=>DU" | R65 |
| `CLAUDE_CODE_RELAUNCH_TERMINAL_SIZE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RELAUNCH_TERMINAL_SIZE:()=>NU" | R7 |
| `CLAUDE_CODE_SCROLL_SPEED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SCROLL_SPEED:()=>WU" | R21 |
| `CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS:()=>SD" | R54 |
| `CLAUDE_CODE_SYNTAX_HIGHLIGHT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SYNTAX_HIGHLIGHT:()=>CN" | R4 |
| `CLAUDE_CODE_TERMINAL_RECORDING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TERMINAL_RECORDING:()=>Y_" | R66 |
| `CLAUDE_CODE_TMUX_TRUECOLOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TMUX_TRUECOLOR:()=>ON" | R5 |
| `CLAUDE_CODE_TUI_ASKED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TUI_ASKED:()=>RN" | R8 |
| `CLAUDE_CODE_TUI_JUST_SWITCHED` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TUI_JUST_SWITCHED:()=>cN" | R7 |
| `CLAUDE_CODE_TUI_TRIAL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_TUI_TRIAL:()=>pN" | R8 |
| `CLAUDE_FORCE_DISPLAY_SURVEY` | env-var | chunk-gw03y702.js: "CLAUDE_FORCE_DISPLAY_SURVEY:()=>IN" | R39 |
| `COLORFGBG` | env-var | chunk-gw03y702.js: "COLORFGBG:()=>eT" | R5 |
| `COLORTERM` | env-var | chunk-gw03y702.js: "COLORTERM:()=>rT" | R5 |
| `EDITOR` | env-var | chunk-gw03y702.js: "EDITOR:()=>jA" | R49 |
| `FORCE_COLOR` | env-var | chunk-gw03y702.js: "FORCE_COLOR:()=>ET" | R5 |
| `GH_CONFIG_DIR` | env-var | chunk-19h2agpx.js: "g.HOME&&IP(g.HOME,".config"),D=g.GH_CONFIG_DIR" | R30 |
| `GH_ENTERPRISE_TOKEN` | env-var | chunk-19h2agpx.js: "y_e(process.env.GH_HOST,e)?process.env.GH_ENTERPRISE_TOKEN" | R30 |
| `GH_HOST` | env-var | chunk-19h2agpx.js: "return r.GH_HOST&&!y_e(r.GH_HOST,v?.host)?null:v" | R30 |
| `GH_REPO` | env-var | chunk-19h2agpx.js: ".gh-resolved base$/.exec(s.stdout.trim())?.[1]?.toLowerCase();if(r.GH_REPO" | R30 |
| `GH_TOKEN` | env-var | chunk-19h2agpx.js: "async function HY(e,o){let s=ks(e)?process.env.GH_TOKEN" | R30 |
| `GITHUB_ENTERPRISE_TOKEN` | env-var | chunk-19h2agpx.js: "process.env.GITHUB_ENTERPRISE_TOKEN:void 0;if(s&&!o)return{kind:"token",token:s}" | R30 |
| `GITHUB_TOKEN` | env-var | chunk-19h2agpx.js: "process.env.GITHUB_TOKEN:y_e(process.env.GH_HOST,e)" | R30 |
| `GNOME_TERMINAL_SERVICE` | env-var | chunk-gw03y702.js: "GNOME_TERMINAL_SERVICE:()=>iT" | R64 |
| `INK_SCREEN_READER` | env-var | chunk-gw03y702.js: "INK_SCREEN_READER:()=>uE" | R40 |
| `INTELLIJ_TERMINAL_COMMAND_BLOCKS_REWORKED` | env-var | chunk-gw03y702.js: "INTELLIJ_TERMINAL_COMMAND_BLOCKS_REWORKED:()=>gT" | R64 |
| `INTELLIJ_TERMINAL_COMMAND_BLOCKS` | env-var | chunk-gw03y702.js: "INTELLIJ_TERMINAL_COMMAND_BLOCKS:()=>YT" | R64 |
| `ITERM_SESSION_ID` | env-var | chunk-gw03y702.js: "ITERM_SESSION_ID:()=>RT" | R64 |
| `KITTY_WINDOW_ID` | env-var | chunk-gw03y702.js: "KITTY_WINDOW_ID:()=>pT" | R64 |
| `KONSOLE_VERSION` | env-var | chunk-gw03y702.js: "KONSOLE_VERSION:()=>UT" | R64 |
| `LC_TERMINAL` | env-var | chunk-gw03y702.js: "LC_TERMINAL:()=>OT" | R64 |
| `NO_COLOR` | env-var | chunk-gw03y702.js: "NO_COLOR:()=>tT" | R5 |
| `STY` | env-var | chunk-gw03y702.js: "STY:()=>BT" | R64 |
| `TERM_PROGRAM_VERSION` | env-var | chunk-gw03y702.js: "TERM_PROGRAM_VERSION:()=>DT" | R64 |
| `TERM_PROGRAM` | env-var | chunk-gw03y702.js: "TERM_PROGRAM:()=>CT" | R64 |
| `TERM` | env-var | chunk-gw03y702.js: "TERM:()=>nT" | R64 |
| `TERMINAL_EMULATOR` | env-var | chunk-gw03y702.js: "TERMINAL_EMULATOR:()=>LT" | R64 |
| `TERMINATOR_UUID` | env-var | chunk-gw03y702.js: "TERMINATOR_UUID:()=>TT" | R64 |
| `TILIX_ID` | env-var | chunk-gw03y702.js: "TILIX_ID:()=>cT" | R64 |
| `TMUX` | env-var | chunk-gw03y702.js: "TMUX:()=>uT" | R64 |
| `VISUAL` | env-var | chunk-gw03y702.js: "VISUAL:()=>ZA" | R49 |
| `VTE_VERSION` | env-var | chunk-gw03y702.js: "VTE_VERSION:()=>xT" | R64 |
| `WEZTERM_PANE` | env-var | chunk-gw03y702.js: "WEZTERM_PANE:()=>PT" | R64 |
| `WSL_DISTRO_NAME` | env-var | chunk-gw03y702.js: "if(process.env.WSL_DISTRO_NAME)return`wsl-${process.env.WSL_DISTRO_NAME}`" | R64 |
| `WT_SESSION` | env-var | chunk-gw03y702.js: "WT_SESSION:()=>MT" | R64 |
| `XTERM_VERSION` | env-var | chunk-gw03y702.js: "XTERM_VERSION:()=>IT" | R64 |
| `ZED_TERM` | env-var | chunk-gw03y702.js: "ZED_TERM:()=>GT" | R64 |
| `ZELLIJ` | env-var | chunk-gw03y702.js: "ZELLIJ:()=>HT" | R64 |
| `!` | other | chunk-7efwbsvy.js: "Tt.startsWith("!"))z.setMode("bash")" | R67 |
| `? for shortcuts` | other | chunk-7efwbsvy.js: "? for shortcuts" | R30 |
| `[keybindings] Chord timeout - cancelling` | other | chunk-b91r404j.js: "[keybindings] Chord timeout - cancelling" | R58 |
| `[Image #N]` | other | `tests/fixtures/terminal/image-paste-120x40.json` (`expected.rule` and `coverage`) | R34 |
| `[Pasted text #N +M lines]` | other | chunk-19h2agpx.js: "D.match.startsWith("[Pasted text #")" | R42 |
| `\u23BF` | other | chunk-d6s07s7y.js: "children:"  \u23BF  "" | R15 |
| `Choose the text style that looks best with your terminal` | other | chunk-k4y2synw.js: "Choose the text style that looks best with your terminal" | R1 |
| `ctrl+y to paste deleted text` | other | chunk-vd2jpngb.js: "ctrl+y to paste deleted text" | R41 |
| `enter to confirm` | other | changelog 2.1.341: "to lower case, such as `enter to confirm`" | R87 |
| `keybindings.json` | other | chunk-e0p5w7mr.js: "$docs:"https://code.claude.com/docs/en/keybindings"" | R58 |
| `picking the thought back up` | other | chunk-d6s07s7y.js: "picking the thought back up" | R24 |
| `Press Ctrl-C again to exit` | other | chunk-95xxf733.js: "Press ${u} again to exit" | R59 |
| `Press up to edit queued messages, Enter to send them now` | other | chunk-7efwbsvy.js: "Press up to edit queued messages, Enter to send them now" | R55 |
| `Removed 1 invisible character` | other | chunk-sgwgm3b0.js: "Removed 1 invisible character" | R78 |
| `Review your answers` | other | chunk-7efwbsvy.js: "Review your answers" | R65 |
| `shell command` | other | chunk-d6s07s7y.js: "shell command" | R79 |
| `Showing detailed transcript` | other | chunk-7efwbsvy.js: "Showing detailed transcript" | R17 |
| `We.pointer` | other | chunk-7efwbsvy.js: "We.pointer" | R75 |
| `stash-hint` | other | chunk-7efwbsvy.js: "key:"stash-hint",kind:"hint"" | R41 |
| `userMessageBackground` | other | chunk-95501bc6.js: "userMessageBackground" | R76 |
| `effort indicator` | other | chunk-7efwbsvy.js: "/effort" | R77 |

## Completeness

Searched on 2026-12-18, with the commands of the root spec's extraction method, from the reference's `modules` folder. Every count equals the root spec's count of that day:

- `option`: 124 and 121 lines. F02 takes the root options `--ax-screen-reader`, `--prefill`, `--prefill-b64` and `--brief`, whose screen and draft behaviour R40, R51 and R19 own (spec D13); subcommand options belong to their subcommands' families.
- `subcommand`: 77 lines. None is F02's.
- `slash-command`: 101 names. F02 lists `/brief` as gated off (D15), and owns `/powerup`, `/color`, `/exit`, `/focus`, `/scroll-speed`, `/terminal-setup`, `/theme`, `/tui` and `/wellbeing`. Reading the 23 files that `rg -l 'type:"(local|local-jsx|prompt)"' .` lists added `/keybindings` and `/statusline`, whose `name` follows other fields. `/copy` (F13), `/btw` (F05) and `/clear` were read and left to their families.
- `keybinding-action`: 178 lines, all F02's (spec D1). Each points to the row of the feature it serves, or to R57. The search's `[a-zA-Z]+` misses the nine actions `strip:jump1` to `strip:jump9` of the same action list; `rg -o -N --no-filename '"[a-zA-Z]+:[a-zA-Z0-9]+"' chunk-z0vtgbmd.js | sort -u` returns 187 lines, and the nine are listed under R57. The item is written as the action list writes it, with a lowercase context (`chat:submit`, spec D3).
- `setting-key`: 237 lines. F02 owns the global `copyOnSelect` preference (R22) and takes the 33 top-level keys whose effect is the screen's form (spec D10). `themes` is a member of the plugin manifest schema in the same file and was left to F10; the nested members of `statusLine`, `spinnerVerbs`, `spinnerTipsOverride`, `breakReminder`, `quietHours` and `spellcheck` are listed through their top-level key.
- `env-var`: 1427 registry names and 390 `process.env` names (1547 distinct). F02 also owns `CLAUDE_CODE_BRIEF` with `--brief` under R19 (D13). F02 originally took the 68 names of spec D9, chosen by reading every name that holds `TUI`, `THEME`, `SPINNER`, `STATUS`, `NOTIF`, `ACCESS`, `SCREEN`, `COLOR`, `TERM`, `VISUAL`, `EDITOR`, `ALT_`, `FLICKER`, `REPAINT`, `MOUSE`, `SCROLL`, `KITTY`, `TITLE`, `PASTE`, `EMOJI`, `FRAME`, `TMUX`, `ITERM`, `WT_`, `VTE`, `ZED`, `STRIKE`, `HIDE`, `SHOW`, `SURVEY` or `AX_`, and its call sites. `CLAUDE_CODE_ALTGR_AS_TEXT` is read in `chunk-ajg1nr7c.js` but is returned by neither search; it is listed because R56 owns it. Ticket 41 (2026-12-20) moved nine names from the root exclusion table here, each read at the call site of its row: `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `GH_HOST`, `GH_REPO` and `GH_CONFIG_DIR` (R30) choose the token, host, repository and `gh` settings folder of the footer's pull request status lookup in `chunk-19h2agpx.js`; `APPDATA` (R63) adds the Windows path of the Alacritty settings file that `/terminal-setup` edits (`chunk-vd2jpngb.js`); `WSL_DISTRO_NAME` (R64) names the terminal `wsl-<distro>` (`chunk-gw03y702.js`). Shared uses: f08/R32 reads `APPDATA` beside `HISTFILE` and `XDG_DATA_HOME` for the shell history discovery of `/auto-mode-setup`, and cites this R63 row; the other reads of `APPDATA` and of `WSL_DISTRO_NAME` (profile folders, WSL path conversion for the IDE and the clipboard) find a folder or a platform as any program does and change no behaviour of their own. The four token names are blanked in the environment of the `gh` call of the same lookup, and `GH_ENTERPRISE_TOKEN` and `GITHUB_ENTERPRISE_TOKEN` also stand in a set of secret names in `chunk-19h2agpx.js`; filtering tokens from shell commands is out of the scope of R30.
- Under D24, `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` goes with F10’s plugin `Image` element (`chunk-4vjqemqg.js`, `QPr` and `J`). The progress mascot is excluded (`chunk-ysk8xgv5.js`, `zzo`, ADR 0003). R34 records the text-only result in the draft and transcript.
- `hook-event`: 35 names. None is F02's; hook events are F10's.
- `tool`: 52 files and 93 definitions. None is F02's; AskUserQuestion and Bash are F08's (spec, Ownership in this family). `tool-input-key` was not read, because F02 owns no tool.
- `message-subtype`: 83 and 5. None is F02's; F01 owns them all (f01 D1).
- `control-subtype`: 111 and 177. None is F02's; they belong to F11.
- `other`: the first-run, image chip, paste, deletion hint, stash tip, spinner words, invisible character notice, exit-hint, queued-message, footer, transcript, question-dialog and chord-timeout strings, the result-row mark, grouped Bash count, the shell-mode prefix, the keybindings file, the terminal glyph table, command backgrounds and the effort indicator, read in the chunks named in their rows.

Read for 2.1.358 (product-parity/D50): the changelog entries after 2.1.337 that the ownership rules give to F02, and the names they hold, searched in the strings of its executable. They add three keybinding actions, `showNotificationPreviews`, three variables and the lower-case hints. `prStatusFooterEnabled` is a key of the state file, which the searches of the settings schema do not print. `Review your answers` has no hit in those strings; f02-terminal-interaction/154 records the page on 2.1.358. `CLAUDE_CODE_NEW_INIT` left R72, because it starts the guided `/init` of f07/R53 and stands in F07's list.

Not reached:

- The env-var names outside the filter of spec D9 were not read one by one. Names whose effect may be F02's without showing it in the name (for example `LANG`, `LC_ALL`, `LC_TIME` and `TZ`, which may change the times R23 draws, and `CLAUDE_CODE_RESUME_HINT_COMMAND`, the resume hint at exit, left to F06) are left to the families that read them.
- `TERMINAL` and `TMUX_PANE` were read and left out: the first names a terminal program to launch (F13), the second a pane for teammates (F12).
- The verification of 2026-12-18 read every name of the filter that this list did not hold. It added `CLAUDE_AX_PREPARK_MS` (R40) and `INTELLIJ_TERMINAL_COMMAND_BLOCKS` and `INTELLIJ_TERMINAL_COMMAND_BLOCKS_REWORKED` (R64), and left `FORCE_CODE_TERMINAL` and `CLAUDE_CODE_NOTIFICATIONS_HOST` (hosts, F13), `CLAUDE_CODE_TMUX_SESSION`, `CLAUDE_CODE_TMUX_PREFIX` and `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS` (the tmux session hint of background Sessions, F12), `TERMUX_VERSION` (the socket folder, f12/R40) and the names whose filter match is a coincidence (`MAX_`, `ACCESS_`, `STATUS_` and the like) to their families.
- The `@internal` setting `clawdFileProgressEnabled` (the progress line of a file sent to or from a connector) was read; it is listed under R72.
- The keybinding contexts' descriptions and the per-action description table in `chunk-z0vtgbmd.js` and its neighbours were not listed as items; the action names are.
- The exit codes of the interactive shell: the trust dialog's exit 1 belongs to F09, and the exit status of the double Ctrl+C is recorded in `tests/fixtures/terminal/exit-paths.json`.
- A `/vim` descriptor was searched (`name:"vim"`) and not found in this build; Vim editing is reached through `editorMode` (R50).
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 32 rows here (4 `option`, 1 `slash-command`, 6 `setting-key`, 21 `env-var`) under R19, R30, R40, R49, R51, R64, R67, R72, R73, R74. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
