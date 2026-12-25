---
name: Threat model (STRIDE)
kind: risk
use: Find out how somebody could attack a system while it can still be changed cheaply
words: threat model, stride, security review, attack, hacker, secure design, abuse cases, security risks, trust boundary, how could someone break in, spoofed, tampered, leaked, break in, attacker, exploit, abuse, vulnerabilities, misuse, steal
rows: What we are working on | Worth protecting | What can go wrong | Did we do a good job
source: White, after Shostack's Four Question Framework, https://github.com/adamshostack/4QuestionFrame (CC BY), and STRIDE as Microsoft describes it, https://learn.microsoft.com/azure/security/develop/threat-modeling-tool-threats (CC BY 4.0)
licence: CC BY 4.0
---
# Threat model: <system>
What we are working on (4 to 10, joined):
  // The way of the data: who, app, service, store. Say on the arrow where it passes from people we do not trust to us.
  <Anybody> -> <App>: <data>, not trusted
Worth protecting (1 to 4):
  // What would hurt most if it leaked, changed or stopped?
What can go wrong (10 to 18, joined):
  // 5 to 9 threats, each on one line with an arrow to what we do: fix it, make it harder, or accept it with a name. Go along the way of the data and ask all six: pretend to be somebody, change data, deny having done it, read what is secret, stop the service, get more rights. Begin with the kind.
  ! Pretend, <a stranger resets a password by phone> -> <call back the number we know>
Did we do a good job (2+):
  // Which test proves each fix, who looked at it from outside the team, and what change makes us do this again?
