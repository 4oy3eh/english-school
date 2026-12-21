import { Trans } from "@lingui/react/macro";
import { Wifi, WifiOff } from "lucide-react";
import { useState } from "react";
import { cn } from "cn";
import { buttonVariants } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { useGetNetwork } from "../api/generated/api.ts";
import { NetworkPanel } from "./NetworkPanel.tsx";

/**
 * The teacher's "Classroom network" button at the foot of the sidebar (in
 * the header on a phone, only its icon): it says whether students on the
 * network reach the app, in words and with an icon, and opens the switch
 * with the addresses and their QR codes.
 */
export function NetworkButton() {
  const [open, setOpen] = useState(false);
  const network = useGetNetwork();
  const isOpen = network.data?.status === 200 && network.data.data.open;
  const Icon = isOpen ? Wifi : WifiOff;
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        className={cn(buttonVariants({ variant: "ghost" }), "max-w-full justify-start")}
      >
        <Icon aria-hidden />
        {/* Only the icon on a phone, where the header is short of room; still read out. */}
        <span className="truncate max-sm:sr-only">
          {isOpen ? <Trans>Network: open</Trans> : <Trans>Network: closed</Trans>}
        </span>
      </DialogTrigger>
      {/* Two QR codes and the note are taller than a phone: the window scrolls. */}
      <DialogContent className="max-h-svh overflow-y-auto sm:max-w-2xl">
        {open ? <NetworkPanel /> : null}
      </DialogContent>
    </Dialog>
  );
}
