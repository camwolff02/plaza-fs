---
id: pmf-3eh6
title: "Harden source installer and verify Linux platform build in CI"
status: in_progress
priority: 1
type: feature
tags: [ci, installer, linux, macos]
---

## Summary

Make source installation fail early with useful Nix disk capacity guidance and run native Linux desktop build checks in platform CI.

## Definition of Done

- Installer checks Nix store free space and reports an actionable message before building when capacity is too low.
- GitHub Actions verifies Linux and macOS desktop builds on pull requests and main updates.
- Development environment documentation describes these checks.
- Repository gate passes.
