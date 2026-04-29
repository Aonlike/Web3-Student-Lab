# Pull Request Guide

This guide explains how to create a clear, reviewable Pull Request for Web3 Student Lab.

## Why this matters

A great PR makes it easy for reviewers to understand your changes and merge them quickly. It should explain:

- what changed
- why it changed
- how it was tested
- any follow-up actions or notes

## PR title format

Use a concise, conventional commit-style title:

- `feat: add collaborative brainstorming canvas`
- `fix: correct dashboard enrollment count`
- `docs: update README with setup steps`
- `chore: upgrade dependencies`

## Use the PR template

Web3 Student Lab includes a PR template at `.github/PULL_REQUEST_TEMPLATE.md`.
When you open a PR, fill in the template completely.

### Required sections

- **Description** - short summary of the change and why it is needed.
- **Reference Issues** - add the issue number(s) your PR closes.
- **Type of Change** - pick one or more types that describe the work.
- **Checklist** - confirm you have tested the code and followed repo guidelines.

## What to include in your PR description

### 1. Summary

Write a concise overview of what the PR changes.

Example:

> Adds a new real-time brainstorming canvas page for students. The canvas uses Yjs collaboration and persists room metadata through the backend.

### 2. Motivation

Explain why the change is important.

Example:

> Enables students to collaborate on smart contract design and share ideas in real time.

### 3. Implementation details

List the main technical changes:

- new frontend route: `frontend/src/app/brainstorm/page.tsx`
- collaborative canvas component: `frontend/src/components/CollaborativeCanvas.tsx`
- Yjs-based sync hook: `frontend/src/hooks/useCanvasCollaboration.ts`
- backend canvas persistence API: `backend/src/routes/canvas.routes.ts`

### 4. Testing

Describe what you ran and what passed.

Example:

- `npm test` in `frontend`
- manual browser test of `/brainstorm`
- verified canvas room creation and backend persistence

### 5. Related issues

Use `Closes #<issue-number>` when relevant. This helps GitHub link the issue automatically.

## Checklist before opening a PR

- [ ] Branch is based on latest `main`
- [ ] Commit messages follow the repo's commit guidelines
- [ ] Code compiles / builds cleanly
- [ ] Tests pass locally
- [ ] No sensitive data is included
- [ ] PR description references the issue and includes expected behavior
- [ ] If applicable, preview deployment URL is added

## Review readiness

Before requesting review:

- rebase or merge the latest `main`
- remove debugging code
- confirm the PR is focused on a single change or related set of changes
- ensure documentation updates are included when needed

## Helpful links

- [PR template](.github/PULL_REQUEST_TEMPLATE.md)
- [Commit guidelines](CONTRIBUTING_GIT.md)
- [Git workflow](docs/GIT_WORKFLOW.md)
- [CICD pipeline guide](docs/CICD_GUIDE.md)

## Good PR examples

- Short, purposeful title
- Clear summary and motivation
- Explicit testing details
- Issue linkage with `Closes #...`
- Minimal unrelated changes
