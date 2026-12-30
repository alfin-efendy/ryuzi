# 0102. Protect saved Provider credentials with the macOS Keychain

- Status: accepted
- Date: 2026-12-30
- Decided by: the owner
- Kind: platform support
- Deviates from reference: yes, Ryuzi binds saved credentials to the operating system user
- Spec: f04/R3; f04/R6; f04/R15; f04/R47; f04/R58
- Amends: 0002; 0017; 0084
- Amended by: none
- Superseded by: none

## Context

The macOS CLI can start a sign-in but the Windows-only credential protector rejects the save. The Provider must remain available after a restart without putting a portable plaintext key or refresh token on disk.

## Decision

On macOS, Ryuzi creates a random 256-bit key in the current user's default [Keychain](https://developer.apple.com/documentation/security/keychain-services) on the first save. It uses the service `Ryuzi` and account `credentials-v1`. Windows keeps current-user DPAPI. Other platforms still refuse to save credentials without a protector.

Ryuzi uses ring's AES-256-GCM with a fresh random nonce per write. The existing Provider, account and method binding is authenticated with the ciphertext. The `dpapi` field retains its historical name for compatibility with the account store. The macOS value has its own version header, nonce, ciphertext and authentication tag.

Reads never create a key. A missing key, access denial or invalid value fails the read. A failed save leaves the previous file intact. Ryuzi does not import another application's credentials or persist credentials supplied through the environment.

## Options not chosen

Storing a separate Keychain item per token would split the store's atomic updates across the file and the Keychain.

## Consequences

macOS can prompt for Keychain access. Removing Ryuzi's Keychain item makes existing credentials unreadable across profiles that used that key. The user must sign in again. Removing an account deletes its encrypted grant and keeps the key for the other accounts.

## Evidence

The credential tests use separate temporary keychains to check restart, scope, rotation and rejection of damaged or misplaced grants. The print tests use synthetic accounts and a loopback Provider for account selection and Combo requests.
