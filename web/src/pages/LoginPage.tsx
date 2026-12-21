import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { TextField } from "@/components/TextField";
import { getMeQueryKey, useLogin } from "../api/generated/api.ts";
import { Problem } from "@/components/states/Problem";

/**
 * Logs in; on success it refreshes the user and goes home, otherwise it
 * passes the reason, in the user's language, to `onFailure`.
 */
function useLoginThenHome(onFailure: (reason: string) => void) {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const failureText = (status: number) => {
    if (status === 401) {
      return t`Wrong username or password.`;
    }
    if (status === 429) {
      return t`Too many wrong passwords. Wait a minute, or ask your teacher to let you in.`;
    }
    return t`The server failed. Try again.`;
  };
  return useLogin({
    mutation: {
      onSuccess: async (response) => {
        // Widened on purpose: the server can also answer a status the
        // document does not list (500), and the client resolves with it.
        const status: number = response.status;
        if (status === 204) {
          await queryClient.invalidateQueries({ queryKey: getMeQueryKey() });
          await navigate({ to: "/" });
          return;
        }
        onFailure(failureText(status));
      },
      onError: () => onFailure(t`The server cannot be reached. Try again.`),
    },
  });
}

/** Username and password form; on success it goes to the home page. */
export function LoginPage() {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const login = useLoginThenHome(setFailure);

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setFailure(null);
    login.mutate({ data: { username, password } });
  };

  return (
    <div className="mx-auto flex max-w-sm flex-col gap-6">
      <h1 className="text-2xl font-semibold">
        <Trans>Log in</Trans>
      </h1>
      <form onSubmit={submit} className="flex flex-col gap-4">
        <TextField
          id="login-username"
          label={<Trans>Username</Trans>}
          value={username}
          onChange={(event) => setUsername(event.target.value)}
          autoComplete="username"
          required
        />
        <TextField
          id="login-password"
          label={<Trans>Password</Trans>}
          type="password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          autoComplete="current-password"
          required
        />
        <Button type="submit" disabled={login.isPending}>
          <Trans>Log in</Trans>
        </Button>
        {failure && <Problem>{failure}</Problem>}
      </form>
    </div>
  );
}
