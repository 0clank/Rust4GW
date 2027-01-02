// What the website stores about people. Whoever changes what is stored changes this page as well.

import "../site/look.css";
import "./style.css";
import { Bar } from "../site/bar";

export const PrivacyPage = ({ contact }: { contact: string }) => (
  <>
    <Bar />
    <main className="text-page">
      <h1>What this website stores</h1>
      <p>Everything here works without an account. No advertisement, no other company that counts visitors, and nothing is sold.</p>

      <h2>In your browser</h2>
      <p>Your teams, ways and settings, and the simulations that you have played. They stay there until you delete them. Without an account, nobody else sees whose they are.</p>

      <h2>What you simulate</h2>
      <p>
        When you simulate a team, your browser sends which skills, runes and weapons it has and how each run ended, for the <a href="/leaderboard">leaderboards</a>. It does not send who you are or how you call the team. For twelve hours at most the server
        remembers which runs came from the same address, so that it can throw them all away if somebody invents them, and it does not store the address. You can turn this off on the page of the leaderboards.
      </p>

      <h2>With an account</h2>
      <ul>
        <li>Your name, and either your email and what is needed to check your password, or your number at Discord. The password itself is not stored, and Discord is not asked for your email.</li>
        <li>The teams and ways that you save, and what you say you have or have done: heroes, classes, skills, runes, vanquishes, missions, steps of the beginner path, and your build.</li>
        <li>What you share and the collections of teams that you make, with your name next to it: everybody can see that. Which collections you have saved is only for you, others see how many have. Your stars are only shown as part of the mean, and what you report is only for admins.</li>
        <li>Whether a team worked for you in the game, which is only shown as part of a count. If you write something about it, everybody can see that with your name.</li>
        <li>
          The teams with which you take part in the <a href="/tournament">weekly tournament</a> and in <a href="/puzzles">puzzle fights</a>. Everybody can see your name, the name of the team, its classes and its results. What else is in it is only shown if it comes into the finals
          of the tournament.
        </li>
        <li>
          The <a href="/recordings">recordings</a> that you send in. In them is when you played, and the skills, gear and titles of your character and your heroes. What they tell about maps and foes stays with us when you delete them, without anything about you.
        </li>
        <li>One cookie that keeps you signed in for up to 60 days.</li>
      </ul>
      <p>The admins of this website see your name, your email, when you were here last, and how many things you have stored. They do not see what is in them, except for what you share and the recordings that you send in.</p>
      <p>
        On <a href="/account">your account page</a> you can download all of it, and delete the account with everything in it.
      </p>

      <h2>Every visit</h2>
      <p>The server has to know your IP address to answer you, and it counts for a few minutes how often an address asks, so that nobody can overload it. It does not store it. For each day it stores how often each page was opened and by how many visitors, but not by whom.</p>
      <p>
        Pictures come from the <a href="https://wiki.guildwars.com">Guild Wars Wiki</a>, so your browser asks that website for them. If you sign in with Discord, Discord knows that you do.
      </p>

      <h2>In Discord</h2>
      <p>If you use our app in Discord, Discord sends us your command, and with it your name there. The server answers and stores neither. It only counts how often each command was used on a day.</p>

      <h2>Backups</h2>
      <p>The database is copied once a day, without the recordings and the films of simulated fights. What you delete is gone from the last copy after 14 days.</p>

      {contact && (
        <>
          <h2>Contact</h2>
          <p>{contact}</p>
        </>
      )}
      <p className="quiet">This is a website of fans. Guild Wars belongs to ArenaNet and NCSOFT, who have nothing to do with it.</p>
    </main>
  </>
);
