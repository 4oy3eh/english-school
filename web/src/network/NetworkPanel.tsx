import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Info } from "lucide-react";
import { Loading } from "@/components/states/Loading";
import { Problem, Unreachable } from "@/components/states/Problem";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import {
  type Address,
  type NetworkState,
  getGetNetworkQueryKey,
  getQrCodeUrl,
  useGetNetwork,
  useSetNetwork,
} from "../api/generated/api.ts";

/** The switch, then the addresses and the firewall note while it is open. */
export function NetworkPanel() {
  const network = useGetNetwork();
  return (
    <div className="flex flex-col gap-4">
      <DialogHeader>
        <DialogTitle>
          <Trans>Classroom network</Trans>
        </DialogTitle>
        <DialogDescription>
          <Trans>
            Students on the same Wi-Fi or network as this computer open the app at its address.
          </Trans>
        </DialogDescription>
      </DialogHeader>
      {network.isPending ? (
        <Loading />
      ) : network.data?.status === 200 ? (
        <NetworkSwitch state={network.data.data} />
      ) : (
        <Unreachable />
      )}
    </div>
  );
}

/** Opens the app to the network or closes it; the state is read again after. */
function NetworkSwitch({ state }: { state: NetworkState }) {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const change = useSetNetwork({
    mutation: {
      onSuccess: async () => {
        await queryClient.invalidateQueries({ queryKey: getGetNetworkQueryKey() });
      },
    },
  });
  const status = change.data?.status;
  return (
    <>
      <Label className="font-normal has-data-disabled:opacity-50">
        <Switch
          checked={state.open}
          disabled={state.fixed || change.isPending}
          onCheckedChange={(open) => change.mutate({ data: { open } })}
        />
        <Trans>Students can connect from this network</Trans>
      </Label>
      {state.fixed ? (
        <p className="text-muted-foreground">
          <Trans>The server's settings keep the app open to the network.</Trans>
        </p>
      ) : null}
      {status === 409 ? (
        <Problem>
          {t`The app could not be opened to the network. Connect this computer to the classroom Wi-Fi or network and try again.`}
        </Problem>
      ) : change.isError || (status !== undefined && status !== 200) ? (
        <Problem>{t`The switch did not change. Try again.`}</Problem>
      ) : null}
      {state.open ? <Addresses addresses={state.addresses} /> : null}
      {state.open && !state.fixed ? <FirewallNote /> : null}
    </>
  );
}

/** Each address with its QR code; with several, which one to show. */
function Addresses({ addresses }: { addresses: Address[] }) {
  return (
    <div className="flex flex-col gap-2">
      {addresses.length > 1 ? (
        <p className="text-muted-foreground">
          <Trans>
            Show students the address of the classroom network; the others belong to a VPN or a
            virtual adapter.
          </Trans>
        </p>
      ) : null}
      <ul className="flex flex-wrap gap-6">
        {addresses.map((address) => (
          <AddressCode key={address.ip} address={address} />
        ))}
      </ul>
    </div>
  );
}

/** One address: its adapter, the login page's address and its QR code. */
function AddressCode({ address }: { address: Address }) {
  const { t } = useLingui();
  const url = address.url;
  return (
    <li className="flex flex-col gap-2">
      {address.interface === "" ? null : (
        <span className="text-muted-foreground">{address.interface}</span>
      )}
      {/* Smaller on a phone, so the address fits on one line there. */}
      <span className="text-lg font-medium break-all sm:text-xl">{url}</span>
      <img
        src={getQrCodeUrl({ ip: address.ip })}
        alt={t`QR code of ${url}`}
        className="size-64 rounded-md border"
      />
    </li>
  );
}

/** What to do when phones do not open the address: a note, not an error. */
function FirewallNote() {
  return (
    <Alert role="note">
      <Info aria-hidden />
      <AlertTitle>
        <Trans>If students cannot open the address</Trans>
      </AlertTitle>
      {/* Balanced lines squeeze the first of several sentences on a phone. */}
      <AlertDescription className="text-pretty">
        <ul className="list-disc pl-4">
          <li>
            <Trans>Their phones must be on the same Wi-Fi as this computer.</Trans>
          </li>
          <li>
            <Trans>
              The first time, Windows asks whether to allow English School on networks: choose
              “Allow access”. It needs an administrator's account; with another account Windows
              blocks the app.
            </Trans>
          </li>
          <li>
            <Trans>
              If it was blocked, an administrator allows English School in “Allow an app or feature
              through Windows Defender Firewall”.
            </Trans>
          </li>
        </ul>
      </AlertDescription>
    </Alert>
  );
}
