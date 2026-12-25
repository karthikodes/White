---
name: Deployment view
kind: architecture
use: Show where software runs, how one reaches it and what happens when a part fails
words: deployment, infrastructure, hosting, cloud architecture, network, servers, kubernetes, aws, azure, regions, environments, production setup, where does it run, nodes, traffic, load balancer, zones, data centre, data center, clusters, runs on, subnets, failover
rows: Comes in through | <Place it runs in> | Data | When something fails, Who can change it, Watched by
source: White, after the C4 model by Simon Brown, https://c4model.com/diagrams/deployment (CC BY 4.0)
licence: CC BY 4.0
---
# Deployment: <system>, <environment>
// One picture for one environment. Say what differs in the others. Write the arrows last.
Comes in through (1+):
  // Address, firewall or gateway: what is open to the internet?
<Place it runs in> (1 to 5):
  // One section for each cloud account, network, cluster or server. In it what runs there, how many of it, and what grows by itself.
Data (1+):
  // Where it lies, in which country, encrypted or not, copied how often. When was a restore last tried?
When something fails (2+):
  // One instance, one zone, the database: what do users notice, for how long, and who does what?
Who can change it (1+):
  // How a new version gets there, who may do it, how to go back.
Watched by (1+):
  // What raises an alarm, and with whom?
<Way in> -> <What runs> -> <Store>
