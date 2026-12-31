# 0006. Mail is translated on this computer

- Status: accepted
- Date: 2026-12-31

## Context
Mail comes in languages that its reader does not know. Services that translate well want the text
of the mail, an account and a key. The models of Firefox Translations are small and free, and the
crate `fxtranslate` runs them without C++ on all three systems. A larger model wrote better
Russian in the trial, but needs 1.35 GB on the disk and minutes for a mail.

## Decision
Letter uses the Firefox models through `fxtranslate`, whose version is pinned, in a helper
process. The default features of the crate stay off: they need processor instructions that not
every computer has, without asking. What the engine returns is checked, and a sentence with other
figures is not shown. `Translator` is a trait, so that another way can stand beside this one.

## Consequences
No text leaves the computer, and it works without a network after one download. The translation is
for understanding: clearly made by a machine, and always marked as such with the original one key
away. Five languages have no model. Letter depends on a young crate and has to host copies of the
models. Packages for x86-64 carry one more program, or translate at a third of the speed.
