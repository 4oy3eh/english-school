import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate, useParams } from "@tanstack/react-router";
import { ArrowLeft, Lock } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Loading } from "@/components/states/Loading";
import { Problem, Unreachable } from "@/components/states/Problem";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import {
  type ListedStudent,
  getMeQueryKey,
  getNamesQueryKey,
  useClaim,
  useLogin,
  useNames,
} from "../api/generated/api.ts";

/** Shortest password the server takes. */
const MIN_PASSWORD = 8;

/** A test's link, as its two parts. */
interface TestLink {
  /** The season, such as `winter-2026`. */
  season: string;
  /** The rest, such as `a2-0900-green-apple`. */
  name: string;
}

/** After logging in: the user is read again and the student's tests open. */
function useToMyTests() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return async () => {
    await queryClient.invalidateQueries({ queryKey: getMeQueryKey() });
    await navigate({ to: "/tests" });
  };
}

/** A free name: the student makes up a password, which takes the name. */
function TakeName({ link, name }: { link: TestLink; name: ListedStudent }) {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const toMyTests = useToMyTests();
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const claim = useClaim({
    mutation: {
      onSuccess: async (response) => {
        const status: number = response.status;
        if (status === 204) {
          await toMyTests();
          return;
        }
        if (status === 409) {
          await queryClient.invalidateQueries({
            queryKey: getNamesQueryKey(link.season, link.name),
          });
          setFailure(t`Someone has just taken this name. If it is yours, tell your teacher.`);
          return;
        }
        if (status === 429) {
          setFailure(t`Too many wrong links from this network. Try again in an hour.`);
          return;
        }
        setFailure(t`The server failed. Try again.`);
      },
      onError: () => setFailure(t`The server cannot be reached. Try again.`),
    },
  });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (password.length < MIN_PASSWORD) {
      setFailure(t`The password needs at least ${MIN_PASSWORD} characters.`);
      return;
    }
    if (password !== again) {
      setFailure(t`The two passwords are different.`);
      return;
    }
    setFailure(null);
    claim.mutate({ ...link, data: { student_id: name.id, password } });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <p className="text-muted-foreground">
        <Trans>
          Make up a password and remember it: with it you come back to the test if the page closes.
          Nobody else can take your name then.
        </Trans>
      </p>
      <TextField
        id="pick-password"
        label={<Trans>New password (at least 8 characters)</Trans>}
        type="password"
        value={password}
        onChange={(event) => setPassword(event.target.value)}
        autoComplete="new-password"
        required
      />
      <TextField
        id="pick-password-again"
        label={<Trans>The same password again</Trans>}
        type="password"
        value={again}
        onChange={(event) => setAgain(event.target.value)}
        autoComplete="new-password"
        required
      />
      <Button type="submit" disabled={claim.isPending}>
        <Trans>This is me: continue</Trans>
      </Button>
      {failure && <Problem>{failure}</Problem>}
    </form>
  );
}

/** A taken name: the student logs in with the password they made up. */
function NameLogin({ name }: { name: ListedStudent }) {
  const { t } = useLingui();
  const toMyTests = useToMyTests();
  const [password, setPassword] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const login = useLogin({
    mutation: {
      onSuccess: async (response) => {
        const status: number = response.status;
        if (status === 204) {
          await toMyTests();
          return;
        }
        if (status === 401) {
          setFailure(t`Wrong password. If you forgot it, ask your teacher to free your name.`);
          return;
        }
        if (status === 429) {
          setFailure(
            t`Too many wrong passwords. Wait a minute, or ask your teacher to let you in.`,
          );
          return;
        }
        setFailure(t`The server failed. Try again.`);
      },
      onError: () => setFailure(t`The server cannot be reached. Try again.`),
    },
  });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setFailure(null);
    login.mutate({ data: { username: name.name, password } });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <p className="text-muted-foreground">
        <Trans>This name is taken. Type the password you made up to continue.</Trans>
      </p>
      <TextField
        id="pick-login-password"
        label={<Trans>Password</Trans>}
        type="password"
        value={password}
        onChange={(event) => setPassword(event.target.value)}
        autoComplete="current-password"
        required
      />
      <Button type="submit" disabled={login.isPending}>
        <Trans>Continue</Trans>
      </Button>
      {failure && <Problem>{failure}</Problem>}
    </form>
  );
}

/** The chosen name with its form, and a way back to the list. */
function Chosen({ link, name, back }: { link: TestLink; name: ListedStudent; back: () => void }) {
  return (
    <div className="flex flex-col gap-4">
      <Button variant="ghost" className="self-start" onClick={back}>
        <ArrowLeft aria-hidden />
        <Trans>Another name</Trans>
      </Button>
      <h2 className="text-xl font-semibold">{name.name}</h2>
      {name.taken ? <NameLogin name={name} /> : <TakeName link={link} name={name} />}
    </div>
  );
}

/** The list of names: a free name takes a new password, a taken one logs in. */
function NameList({
  names,
  choose,
}: {
  names: ListedStudent[];
  choose: (name: ListedStudent) => void;
}) {
  return (
    <ul className="flex flex-col gap-2">
      {names.map((name) => (
        <li key={name.id}>
          <Button
            variant="outline"
            className="h-auto w-full justify-between py-3 text-base"
            onClick={() => choose(name)}
          >
            <span>{name.name}</span>
            {name.taken && (
              <span className="flex items-center gap-1 text-sm text-muted-foreground">
                <Lock aria-hidden className="size-4" />
                <Trans>In progress</Trans>
              </span>
            )}
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** The page of a link that is unknown, or whose test is not open now: the same words for both. */
function NotOpen() {
  return (
    <Problem>
      <Trans>This test is not open now. Check the link or the time with your teacher.</Trans>
    </Problem>
  );
}

/**
 * A test's list of names by its link (`/winter-2026/a2-0900-green-apple`):
 * the student picks their name; a free one takes a new password, a taken
 * one asks for it. Open only while the test's window is. A first part that
 * is not a season never reaches it (`isLinkSeason`, the route's check).
 */
export function PickNamePage() {
  const link: TestLink = useParams({ from: "/bare/$season/$name" });
  const names = useNames(link.season, link.name);
  const [chosen, setChosen] = useState<ListedStudent | null>(null);
  if (names.isPending) {
    return <Loading />;
  }
  if (names.isError) {
    return <Unreachable />;
  }
  const status: number = names.data.status;
  if (names.data.status !== 200) {
    if (status === 404) {
      return <NotOpen />;
    }
    if (status === 429) {
      return (
        <Problem>
          <Trans>Too many wrong links from this network. Try again in an hour.</Trans>
        </Problem>
      );
    }
    return (
      <Problem>
        <Trans>The server failed. Reload the page.</Trans>
      </Problem>
    );
  }
  const list = names.data.data;
  return (
    <div className="mx-auto flex max-w-md flex-col gap-6">
      <div className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold">{list.title}</h1>
        {!chosen && (
          <p className="text-muted-foreground">
            <Trans>Find your name.</Trans>
          </p>
        )}
      </div>
      {chosen ? (
        <Chosen link={link} name={chosen} back={() => setChosen(null)} />
      ) : (
        <NameList names={list.students} choose={setChosen} />
      )}
    </div>
  );
}
