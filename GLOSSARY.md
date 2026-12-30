# Ryuzi

A developer works in a **Workspace** through a **Session**. Access to a **Provider** is distinct from choosing the **Model** that handles the conversation.

## Language

**Provider**:
A source of access to one or more **Models**.
_Avoid_: Account

**Model**:
A choice offered by a **Provider** for handling conversation requests.

**Combo**:
A named, ordered list of targets, each a **Provider**, an account and a **Model**. The user chooses a strategy that determines the order in which Ryuzi tries them for each **Turn**.

**Account switch**:
The user's standing choice, for one **Provider**, that a limit reached on one saved account lets the **Session** go on with the next one there. It is distinct from a **Combo**, which orders targets for each **Turn** and may name several **Providers**.

**Default Model**:
The **Model** designated as the initial choice for a **Provider**. It is distinct from the **Active Model** of a **Session**.

**Provider Credential**:
Proof of a user's access to a **Provider**. Holding a credential does not select an **Active Model**.

**Session**:
A single working conversation between a user and Ryuzi, including its history of turns.
_Avoid_: Login session

**Conversation History**:
The ordered turns in a **Session**. Signing in to a **Provider** and choosing a **Model** are not conversation turns.

**Active Model**:
The **Model** selected to handle the next request in a **Session**. A **Session** may retain its **Conversation History** without an **Active Model**.
_Avoid_: Active provider

**Workspace**:
The project root and any additional roots brought into scope for work in a **Session**. Inclusion is not authorization to change files.

**Turn**:
One submitted user prompt and its ordered response and action activity in a **Session**. Streamed fragments are not separate turns.

**Action**:
A proposed operation with a particular target and arguments. Approval of one **Action** does not authorize a different one.

**Checkpoint**:
A point to which selected **Workspace** files can be restored. It is distinct from a point in **Conversation History**.

**Task**:
An identifiable activity owned by a **Session** that can produce output or require an **Action**. Its output is not necessarily a conversation turn.

**Observer**:
A client following a **Task**. Losing an **Observer** is distinct from stopping the **Task**.

**Observer agent**:
A sub-agent that an agent type's `observer` member names to watch each conversation of that type. It is sent a digest of what that conversation does and may report to it. It takes no part in the watched work, and it is distinct from an **Observer**.

**Client**:
A program through which a user opens a **Session** and drives its **Turns**: print mode and the interactive shell today. It is distinct from an **Observer**, which follows a **Task**.

**Client Capabilities**:
The answers a **Client** declares it can give during a **Turn**: a permission question, a question to the user, a plan approval and a sign-in step. Ryuzi asks a **Client** only for the answers it declared and takes the non-interactive outcome for any other. Print mode declares none and the shell all four.
_Avoid_: Interactive flag
