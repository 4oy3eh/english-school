import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useState } from "react";
import { getMeQueryKey, useLogin } from "../api/generated/api.ts";

/** Username and password form; on success it goes to the home page. */
export function LoginPage() {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const login = useLogin({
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
        setFailure(
          status === 401 ? "Wrong username or password." : "The server failed. Try again.",
        );
      },
      onError: () => setFailure("The server cannot be reached. Try again."),
    },
  });

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setFailure(null);
    login.mutate({ data: { username, password } });
  };

  return (
    <form onSubmit={submit}>
      <label>
        Username
        <input value={username} onChange={(event) => setUsername(event.target.value)} required />
      </label>
      <label>
        Password
        <input
          type="password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          required
        />
      </label>
      <button type="submit" disabled={login.isPending}>
        Log in
      </button>
      {failure && <p role="alert">{failure}</p>}
    </form>
  );
}
