import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { CircleUser, LogOut } from "lucide-react";
import { cn } from "cn";
import { buttonVariants } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { type Me, getMeQueryKey, useLogout } from "../api/generated/api.ts";
import type { Section } from "./sections.tsx";

/** Logs out, forgets the user and goes to the login page. */
function useLogoutThenLogin() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useLogout({
    mutation: {
      onSuccess: async () => {
        queryClient.removeQueries({ queryKey: getMeQueryKey() });
        await navigate({ to: "/login" });
      },
    },
  });
}

/**
 * Who is logged in, as a button with their name (only its icon on a
 * phone); it opens a menu with their name, role, the `sections` given
 * (those a phone keeps out of its bottom bar) and "Log out".
 */
export function AccountMenu({ me, sections = [] }: { me: Me; sections?: Section[] }) {
  const logout = useLogoutThenLogin();
  const navigate = useNavigate();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        className={cn(buttonVariants({ variant: "ghost" }), "max-w-full justify-start")}
      >
        <CircleUser aria-hidden />
        {/* Only the icon on a phone, where the header is short of room; still read out. */}
        <span className="truncate max-sm:sr-only">{me.username}</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent className="min-w-48">
        <DropdownMenuGroup>
          <DropdownMenuLabel className="flex flex-col gap-1">
            <span className="font-medium text-foreground">{me.username}</span>
            {me.role === "teacher" ? (
              <Trans>Logged in as a teacher.</Trans>
            ) : (
              <Trans>Logged in as a student.</Trans>
            )}
          </DropdownMenuLabel>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        {sections.map((section) => (
          <DropdownMenuItem key={section.to} onClick={() => void navigate({ to: section.to })}>
            <section.icon aria-hidden />
            {section.label}
          </DropdownMenuItem>
        ))}
        <DropdownMenuItem disabled={logout.isPending} onClick={() => logout.mutate()}>
          <LogOut aria-hidden />
          <Trans>Log out</Trans>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
