# sv

Everything you need to build a Svelte project, powered by [`sv`](https://github.com/sveltejs/cli).

## Creating a project

If you're seeing this, you've probably already done this step. Congrats!

```sh
# create a new project
npx sv create my-app
```

To recreate this project with the same configuration:

```sh
# recreate this project
npx sv create --template minimal --types ts --no-install web
```

## Developing

Run `make demo` from the repository root, then open
http://127.0.0.1:18791/habits. It serves both the UI and API with sample data
that resets on restart.

For hot reload, leave the demo running and run `bun run dev` from `web/` in a
second terminal. The dev server alone cannot serve `/api` requests.

## Building

To create a production version of your app:

```sh
npm run build
```

You can preview the production build with `npm run preview`.

> To deploy your app, you may need to install an [adapter](https://svelte.dev/docs/kit/adapters) for your target environment.
