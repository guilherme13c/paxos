#!/bin/bash

# Ensure the project is built in release mode for speed
cargo build --release

# Arrays of parameters to test
N_VALUES=(3 10 30 70 100)
F_VALUES=(1 4 14 34 49)
ALPHA_VALUES=(0.0 0.1 1.0)
T_LE=500 # Adjust as needed

echo "N,f,alpha,t_le,latency" >results.csv

for i in "${!N_VALUES[@]}"; do
  N="${N_VALUES[$i]}"
  F="${F_VALUES[$i]}"

  for ALPHA in "${ALPHA_VALUES[@]}"; do
    # Run 5 times for the average, as requested
    for RUN in {1..5}; do
      echo "Running N=$N, f=$F, alpha=$ALPHA, Run $RUN..."

      # Run the executable, grep for our LATENCY METRIC tag, and take the first line
      # (since consensus latency is defined as the time the *first* process decides)
      METRIC_LINE=$(./target/release/paxos $N $F $ALPHA $T_LE | grep "\[LATENCY METRIC\]" | head -n 1)

      if [ -n "$METRIC_LINE" ]; then
        # Extract the latency time (everything after the word 'at ')
        LATENCY=$(echo "$METRIC_LINE" | sed -n 's/.*at //p')

        # Write the parsed variables as a comma-separated row
        echo "$N,$F,$ALPHA,$T_LE,$LATENCY" >>results.csv
      else
        # If the simulation finishes without a decision, record it so the CSV stays aligned
        echo "$N,$F,$ALPHA,$T_LE,TIMEOUT" >>results.csv
      fi
    done
  done
done

echo "Experiments complete! Results saved to results.csv"
