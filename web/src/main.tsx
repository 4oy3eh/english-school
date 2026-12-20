import { i18n } from "@lingui/core";
import { I18nProvider } from "@lingui/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// The font is imported here, not in index.css, so that Vite's licence
// notices (build.license) list it: they cover only modules of the JS bundle.
import "@fontsource-variable/geist";
import "./index.css";
import { activateLocale, initialLocale } from "./i18n/i18n.ts";
import { createAppRouter } from "./router.tsx";
import { applySavedTheme } from "./theme/theme.ts";

// The theme comes first: the role is known only after the server answers.
applySavedTheme();

const root = document.getElementById("root");
if (!root) {
  throw new Error("index.html has no #root element");
}

const queryClient = new QueryClient();
const router = createAppRouter(queryClient);

// The first screen is already in the user's language.
await activateLocale(initialLocale());

createRoot(root).render(
  <StrictMode>
    <I18nProvider i18n={i18n}>
      <QueryClientProvider client={queryClient}>
        <RouterProvider router={router} />
      </QueryClientProvider>
    </I18nProvider>
  </StrictMode>,
);
